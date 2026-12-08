//! The default transport against a local server: no redirects, no cookies, the body limit.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread::JoinHandle;

use lidl::support::{HttpRequest, MAX_BODY_BYTES, ReqwestTransport, Transport, TransportError};
use lidl::{Config, Lidl, Reason};

fn read_request(stream: &mut TcpStream) -> String {
    let mut request = Vec::new();
    let mut buffer = [0_u8; 1024];
    while !request.windows(4).any(|window| window == b"\r\n\r\n") {
        let read = stream.read(&mut buffer).unwrap();
        if read == 0 {
            break;
        }
        request.extend_from_slice(&buffer[..read]);
    }

    String::from_utf8_lossy(&request).into_owned()
}

/// Serves the given raw responses, one per connection, and returns the base URL and a handle
/// that yields the raw requests it saw.
fn serve(responses: Vec<Vec<u8>>) -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let handle = std::thread::spawn(move || {
        let mut seen = Vec::new();
        for response in responses {
            let (mut stream, _) = listener.accept().unwrap();
            let request = read_request(&mut stream);
            seen.push(request);
            drop(stream.write_all(&response));
        }

        seen
    });

    (base, handle)
}

fn transport() -> ReqwestTransport {
    ReqwestTransport::new(&Config::new()).unwrap()
}

fn get(url: &str, headers: &[(&str, &str)]) -> HttpRequest {
    HttpRequest {
        url: url.to_owned(),
        headers: headers
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
    }
}

#[tokio::test]
async fn it_returns_status_lowercase_headers_and_body() {
    let (base, server) = serve(vec![
        b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nX-Multi: a\r\nX-Multi: b\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}".to_vec(),
    ]);

    let response = transport()
        .send(get(
            &format!("{base}/v4/flyer?x=1"),
            &[
                ("x-apikey", "test-key-000000000000000000000000"),
                ("Accept", "application/json"),
            ],
        ))
        .await
        .unwrap();

    assert_eq!(response.status, 200);
    assert_eq!(response.body, "{}");
    assert_eq!(response.header("content-type"), "application/json");
    assert_eq!(response.header("x-multi"), "a, b");
    let seen = server.join().unwrap();
    assert!(seen[0].starts_with("GET /v4/flyer?x=1 HTTP/1.1"));
    assert!(
        seen[0]
            .to_lowercase()
            .contains("x-apikey: test-key-000000000000000000000000")
    );
    assert!(seen[0].to_lowercase().contains("accept: application/json"));
}

#[tokio::test]
async fn it_does_not_follow_redirects_and_keeps_no_cookies() {
    let (base, server) = serve(vec![
        b"HTTP/1.1 302 Found\r\nLocation: /elsewhere\r\nSet-Cookie: session=abc\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
        b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
    ]);
    let transport = transport();

    let first = transport
        .send(get(&format!("{base}/start"), &[]))
        .await
        .unwrap();
    transport
        .send(get(&format!("{base}/next"), &[]))
        .await
        .unwrap();

    assert_eq!(first.status, 302);
    assert_eq!(first.header("location"), "/elsewhere");
    let seen = server.join().unwrap();
    assert_eq!(seen.len(), 2);
    assert!(seen[1].starts_with("GET /next "));
    assert!(!seen[1].to_lowercase().contains("cookie"));
}

#[tokio::test]
async fn it_stops_reading_a_body_over_the_limit() {
    let mut response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        MAX_BODY_BYTES + 1
    )
    .into_bytes();
    response.extend(std::iter::repeat_n(b'a', MAX_BODY_BYTES + 1));
    let (base, server) = serve(vec![response]);

    let result = transport().send(get(&format!("{base}/big"), &[])).await;

    assert_eq!(result.unwrap_err(), TransportError::TooLarge);
    drop(server.join());
}

#[tokio::test]
async fn it_reports_an_unreachable_host_without_the_url() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);

    let result = transport()
        .send(get(&format!("{base}/secret-path"), &[]))
        .await;

    let error = result.unwrap_err();
    assert!(matches!(error, TransportError::Connection { .. }));
    assert!(!error.to_string().contains("secret-path"));
}

#[tokio::test]
async fn the_default_client_talks_to_a_configured_local_origin() {
    let body = r#"{"success":true,"flyer":{"id":"local"}}"#;
    let (base, server) = serve(vec![format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()]);
    let lidl = Lidl::with_config(Config::new().with_leaflets_base_url(base)).unwrap();

    let leaflet = lidl.leaflets().get("hah-wk50-2026").await.unwrap();

    assert_eq!(leaflet.id, "local");
    let seen = server.join().unwrap();
    assert!(seen[0].starts_with("GET /v4/flyer?flyer_identifier=hah-wk50-2026 HTTP/1.1"));
    assert!(
        seen[0]
            .to_lowercase()
            .contains("user-agent: lidl-rust/0.1.0")
    );
}

#[tokio::test]
async fn the_default_client_reports_a_connection_error_for_a_closed_port() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let lidl = Lidl::with_config(
        Config::new()
            .with_leaflets_base_url(base)
            .with_read_attempts(1),
    )
    .unwrap();

    let error = lidl.leaflets().get("hah-wk50-2026").await.unwrap_err();

    assert_eq!(error.reason(), Reason::Connection);
}
