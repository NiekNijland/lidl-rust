use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::support::{BoxFuture, HttpRequest, HttpResponse, Transport, TransportError};

type Reply = Result<HttpResponse, TransportError>;
type Responder = Box<dyn Fn(&HttpRequest) -> Reply + Send + Sync>;

enum Queued {
    Fixed(Reply),
    Dynamic(Responder),
}

#[derive(Default)]
struct State {
    queue: VecDeque<Queued>,
    routes: BTreeMap<String, VecDeque<Queued>>,
    fixed: BTreeMap<String, HttpResponse>,
    requests: Vec<HttpRequest>,
}

/// [`Transport`] with scripted replies, recording every request.
///
/// Replies are queued per path
/// ([`FakeTransport::on`], preferred) or globally ([`FakeTransport::queue`]), and
/// [`FakeTransport::always`] answers a path once its queues are empty. A request without a
/// scripted reply fails with a connection error instead of reaching the network.
#[derive(Default)]
pub struct FakeTransport {
    state: Mutex<State>,
}

impl fmt::Debug for FakeTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeTransport")
            .field("requests", &self.request_count())
            .finish_non_exhaustive()
    }
}

impl FakeTransport {
    /// Creates a transport without scripted replies.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Queues a response for any path, consumed in order.
    pub fn queue(&self, response: HttpResponse) -> &Self {
        self.state().queue.push_back(Queued::Fixed(Ok(response)));
        self
    }

    /// Queues a connection failure for any path.
    pub fn queue_error(&self) -> &Self {
        self.state()
            .queue
            .push_back(Queued::Fixed(Err(TransportError::connection(
                "The HTTP exchange could not be completed.",
            ))));
        self
    }

    /// Queues a failure for any path, for example [`TransportError::TooLarge`].
    pub fn queue_failure(&self, error: TransportError) -> &Self {
        self.state().queue.push_back(Queued::Fixed(Err(error)));
        self
    }

    /// Queues a function that builds the reply from the request it receives.
    pub fn queue_responder<F>(&self, responder: F) -> &Self
    where
        F: Fn(&HttpRequest) -> Reply + Send + Sync + 'static,
    {
        self.state()
            .queue
            .push_back(Queued::Dynamic(Box::new(responder)));
        self
    }

    /// Queues a response for one path (for example `/v4/flyer`), consumed in order and
    /// preferred over [`FakeTransport::queue`].
    pub fn on(&self, path: &str, response: HttpResponse) -> &Self {
        self.route(path, Queued::Fixed(Ok(response)))
    }

    /// Queues a connection failure for one path.
    pub fn on_error(&self, path: &str) -> &Self {
        self.route(
            path,
            Queued::Fixed(Err(TransportError::connection(
                "The HTTP exchange could not be completed.",
            ))),
        )
    }

    /// Queues a function that builds the reply for one path.
    pub fn on_responder<F>(&self, path: &str, responder: F) -> &Self
    where
        F: Fn(&HttpRequest) -> Reply + Send + Sync + 'static,
    {
        self.route(path, Queued::Dynamic(Box::new(responder)))
    }

    /// Answers every request to a path with the same response once its queues are empty.
    pub fn always(&self, path: &str, response: HttpResponse) -> &Self {
        self.state().fixed.insert(path.to_owned(), response);
        self
    }

    fn route(&self, path: &str, queued: Queued) -> &Self {
        self.state()
            .routes
            .entry(path.to_owned())
            .or_default()
            .push_back(queued);
        self
    }

    /// All requests received so far, in order.
    #[must_use]
    pub fn requests(&self) -> Vec<HttpRequest> {
        self.state().requests.clone()
    }

    /// The requests received for one path.
    #[must_use]
    pub fn requests_to(&self, path: &str) -> Vec<HttpRequest> {
        self.state()
            .requests
            .iter()
            .filter(|request| request.path() == path)
            .cloned()
            .collect()
    }

    /// The URLs of all requests, in order.
    #[must_use]
    pub fn urls(&self) -> Vec<String> {
        self.state()
            .requests
            .iter()
            .map(|request| request.url.clone())
            .collect()
    }

    /// Number of requests received so far.
    #[must_use]
    pub fn request_count(&self) -> usize {
        self.state().requests.len()
    }
}

impl Transport for FakeTransport {
    fn send(&self, request: HttpRequest) -> BoxFuture<'_, Reply> {
        let path = request.path();
        let (next, fallback) = {
            let mut state = self.state();
            state.requests.push(request.clone());
            let next = state
                .routes
                .get_mut(&path)
                .and_then(VecDeque::pop_front)
                .or_else(|| state.queue.pop_front());

            (next, state.fixed.get(&path).cloned())
        };
        let reply = match (next, fallback) {
            (Some(Queued::Fixed(reply)), _) => reply,
            (Some(Queued::Dynamic(responder)), _) => responder(&request),
            (None, Some(response)) => Ok(response),
            (None, None) => Err(TransportError::connection(
                "No scripted response for this request.",
            )),
        };

        Box::pin(async move { reply })
    }
}
