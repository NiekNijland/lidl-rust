//! The store API key must never be printed, logged, or written to a fixture or golden file.

use std::sync::Arc;
use std::time::Duration;

use lidl::support::HttpResponse;
use lidl::testing::{FakeClock, FakeLidl, FakeTransport, STORES_PATH};
use lidl::{Config, Lidl, StoreSearch};
use serde_json::json;

use super::common::{FAKE_KEY, fixture};

const DISCOVERED: &str = "fake00discovered00key0000000000a";

#[tokio::test]
async fn a_supplied_key_never_appears_in_debug_output_or_error_text() {
    let key = format!("k3y-{}", "s".repeat(28));
    let transport = Arc::new(FakeTransport::new());
    transport.always(STORES_PATH, HttpResponse::new(500, "oops"));
    let config = Config::new()
        .with_request_interval(Duration::ZERO)
        .with_stores_api_key(key.clone());
    let client = Lidl::builder()
        .config(config.clone())
        .transport(Arc::<FakeTransport>::clone(&transport))
        .clock(Arc::new(FakeClock::new()))
        .build()
        .unwrap();

    let error = client
        .stores()
        .near(52.0, 4.0, &StoreSearch::new())
        .await
        .unwrap_err();

    for printed in [
        format!("{error}"),
        format!("{error:?}"),
        format!("{error:#?}"),
        format!("{client:?}"),
        format!("{client:#?}"),
        format!("{config:?}"),
        format!("{config:#?}"),
        format!("{:?}", transport.requests()),
        format!("{:#?}", transport.requests()),
        format!("{transport:?}"),
        format!("{:?}", client.stores()),
    ] {
        assert!(!printed.contains(&key), "{printed}");
    }
    assert!(format!("{config:?}").contains("[redacted]"));
    assert_eq!(
        transport.requests()[0].header("x-apikey"),
        Some(key.as_str())
    );
}

#[tokio::test]
async fn a_discovered_key_is_never_printed_either() {
    let fake = FakeLidl::with_config(Config::new()).unwrap();
    fake.transport().on(
        "/s/nl-NL/winkel/",
        HttpResponse::html(
            200,
            "<link href=\"/s/storesearch-frontend/26_23_4/base.css\">",
        ),
    );
    fake.transport().on(
        "/s/storesearch-frontend/26_23_4/entry/index.js",
        HttpResponse::new(200, format!("headers:{{`x-apikey`,`{DISCOVERED}`}}"))
            .with_header("content-type", "text/javascript"),
    );
    fake.transport()
        .on(STORES_PATH, HttpResponse::json(200, &json!({"items": []})));

    fake.client()
        .stores()
        .near(52.0, 4.0, &StoreSearch::new())
        .await
        .unwrap();

    for printed in [
        format!("{:?}", fake.client()),
        format!("{:#?}", fake.client()),
        format!("{:?}", fake.client().stores()),
        format!("{:?}", fake.transport().requests()),
        format!("{fake:?}"),
    ] {
        assert!(!printed.contains(DISCOVERED), "{printed}");
    }
}

#[tokio::test]
async fn the_fake_key_is_not_in_error_messages_of_any_failing_call() {
    let fake = FakeLidl::new();
    fake.transport().always(
        STORES_PATH,
        HttpResponse::new(401, format!("x-apikey {FAKE_KEY}"))
            .with_header("content-type", "application/json"),
    );

    let error = fake
        .client()
        .stores()
        .near(52.0, 4.0, &StoreSearch::new())
        .await
        .unwrap_err();

    assert!(!format!("{error} {error:?}").contains(FAKE_KEY));
}

#[test]
fn the_fixtures_and_goldens_do_not_contain_a_store_key_shape_next_to_x_apikey() {
    let root = env!("CARGO_MANIFEST_DIR");
    let shape = regex::Regex::new("x-apikey`,`[A-Za-z0-9]{32}").unwrap();

    for entry in std::fs::read_dir(format!("{root}/tests/fixtures")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        assert!(!shape.is_match(&fixture(&name)), "{name}");
    }
    for entry in std::fs::read_dir(format!("{root}/golden")).unwrap() {
        let path = entry.unwrap().path();
        let contents = std::fs::read_to_string(&path).unwrap().to_lowercase();
        assert!(!contents.contains("apikey"), "{}", path.display());
    }
}

fn text_files(directory: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for path in entries.map(|entry| entry.unwrap().path()) {
        if path.is_dir() {
            text_files(&path, found);
        } else if path
            .extension()
            .is_some_and(|ext| ext == "rs" || ext == "md")
        {
            found.push(path);
        }
    }
}

#[test]
fn no_source_or_doc_file_names_a_real_key_shape() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let shape = regex::Regex::new("x-apikey`,`[A-Za-z0-9]{32}").unwrap();
    let mut files = Vec::new();
    for directory in ["src", "tests/suite", "docs"] {
        text_files(&root.join(directory), &mut files);
    }

    assert_ne!(files.len(), 0);
    for path in files.iter().filter(|path| !path.ends_with("redaction.rs")) {
        let contents = std::fs::read_to_string(path).unwrap();
        assert!(!shape.is_match(&contents), "{}", path.display());
    }
}
