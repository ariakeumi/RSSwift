// Services and their existing content tests run independently of GPUI rendering.
#![allow(dead_code)]

#[path = "../src/request_epoch.rs"]
mod request_epoch;
#[path = "../src/services/mod.rs"]
mod services;

use panda_core::Scope;
use services::{AppServices, Command};
use tokio::sync::oneshot;

#[test]
fn worker_routes_local_reads_and_checks_provider_operations() {
    let dir = tempfile::tempdir().unwrap();
    let services = AppServices::start(
        dir.path().join("library.sqlite3"),
        dir.path().join("providers.json"),
        dir.path().join("translator.json"),
        dir.path().join("plugins"),
        "local",
        panda_providers::ProviderSettingsMap::new(),
        false,
        30,
        services::ArticleFetchNetwork::default(),
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (reply, response) = oneshot::channel();
    services.send(Command::Snapshot {
        scope: Scope::All,
        search: String::new(),
        limit: 20,
        after: None,
        include_feeds: true,
        reply,
    });
    let snapshot = runtime.block_on(async {
        tokio::time::timeout(std::time::Duration::from_secs(5), response)
            .await
            .unwrap()
            .unwrap()
            .unwrap()
    });
    assert!(snapshot.feeds.is_empty());
    assert!(snapshot.articles.is_empty());
    assert!(!snapshot.has_more);

    services.set_workspace("provider:freshrss");
    let (reply, response) = oneshot::channel();
    services.send(Command::UpdateFeed {
        id: 1,
        title: "Example".into(),
        folder: None,
        feed_url: "https://example.com/feed".into(),
        auto_translate_titles: false,
        reply,
    });
    let result = runtime.block_on(async {
        tokio::time::timeout(std::time::Duration::from_secs(5), response)
            .await
            .unwrap()
            .unwrap()
    });
    assert_eq!(
        result.unwrap_err(),
        "Feed editing is currently available in local mode only"
    );

    let (reply, response) = oneshot::channel();
    services.send(Command::Refresh {
        force: false,
        progress: None,
        reply,
    });
    let result = runtime.block_on(async {
        tokio::time::timeout(std::time::Duration::from_secs(5), response)
            .await
            .unwrap()
            .unwrap()
    });
    assert_eq!(
        result.unwrap_err(),
        "Connect the selected provider before syncing"
    );
}

async fn wait_for_sync_progress(
    updates: &mut tokio::sync::watch::Receiver<services::SyncProgress>,
    expected: services::SyncProgress,
) {
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            if *updates.borrow_and_update() == expected {
                break;
            }
            updates.changed().await.unwrap();
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn freshrss_sync_reports_progress_while_waiting_for_pages() {
    use services::SyncProgress;
    use std::io::{Read as _, Write as _};
    use std::sync::mpsc;

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let (release_first, first) = mpsc::channel();
    let (release_second, second) = mpsc::channel();
    let server = std::thread::spawn(move || {
        let responses = [
            ("accounts/ClientLogin", "SID=test\nAuth=test\n", None),
            ("reader/api/0/token", "token", None),
            (
                "subscription/list",
                r#"{"subscriptions":[{"id":"feed/42","title":"Example","url":"https://example.com/rss"}]}"#,
                None,
            ),
            (
                "stream/contents/reading-list",
                r#"{"items":[{"id":"1","origin":{"streamId":"feed/42"},"title":"First","summary":{"content":"<p>First</p>"}}],"continuation":"next"}"#,
                Some(first),
            ),
            (
                "c=next",
                r#"{"items":[{"id":"2","origin":{"streamId":"feed/42"},"title":"Second","summary":{"content":"<p>Second</p>"}}]}"#,
                Some(second),
            ),
        ];
        for (path, body, release) in responses {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            let mut request = [0u8; 4096];
            let count = stream.read(&mut request).unwrap();
            assert!(String::from_utf8_lossy(&request[..count]).contains(path));
            if let Some(release) = release {
                release
                    .recv_timeout(std::time::Duration::from_secs(5))
                    .unwrap();
            }
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let mut settings = panda_providers::ProviderSettingsMap::new();
    settings.insert(
        panda_providers::ProviderKind::FreshRss,
        panda_providers::ProviderSettings {
            endpoint,
            username: "reader".into(),
            secret: "test-password".into(),
        },
    );
    let services = AppServices::start(
        dir.path().join("library.sqlite3"),
        dir.path().join("providers.json"),
        dir.path().join("translator.json"),
        dir.path().join("plugins"),
        "provider:freshrss",
        settings,
        false,
        30,
        services::ArticleFetchNetwork::default(),
    );
    let (progress, mut updates) = tokio::sync::watch::channel(SyncProgress::Starting);
    let (reply, mut response) = oneshot::channel();
    services.send(Command::Refresh {
        force: false,
        progress: Some(progress),
        reply,
    });
    wait_for_sync_progress(&mut updates, SyncProgress::FetchingArticles { received: 0 }).await;
    assert!(matches!(
        response.try_recv(),
        Err(oneshot::error::TryRecvError::Empty)
    ));
    release_first.send(()).unwrap();
    wait_for_sync_progress(&mut updates, SyncProgress::FetchingArticles { received: 1 }).await;
    assert!(matches!(
        response.try_recv(),
        Err(oneshot::error::TryRecvError::Empty)
    ));
    release_second.send(()).unwrap();
    assert_eq!(
        tokio::time::timeout(std::time::Duration::from_secs(5), response)
            .await
            .unwrap()
            .unwrap()
            .unwrap(),
        2
    );
    assert_eq!(*updates.borrow(), SyncProgress::Finishing);
    let store = panda_store::Store::open_read_workspace(
        &dir.path().join("library.sqlite3"),
        "provider:freshrss",
    )
    .unwrap();
    assert_eq!(
        store
            .snapshot(Scope::All, "", 20, None, true)
            .unwrap()
            .articles
            .len(),
        2
    );
    server.join().unwrap();
}

#[tokio::test]
async fn local_refresh_reports_counts_and_still_completes_if_progress_is_dropped() {
    use services::SyncProgress;
    use std::io::{Read as _, Write as _};
    use std::sync::mpsc;

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let feed_url = format!("http://{}/rss", listener.local_addr().unwrap());
    let (release, gate) = mpsc::channel();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let mut request = [0u8; 2048];
        assert!(stream.read(&mut request).unwrap() > 0);
        gate.recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        // An unchanged feed still counts as processed.
        stream
            .write_all(b"HTTP/1.1 304 Not Modified\r\nConnection: close\r\n\r\n")
            .unwrap();
    });
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.sqlite3");
    panda_store::Store::migrate(&path).unwrap();
    let connection = rusqlite::Connection::open(&path).unwrap();
    connection
        .execute(
            "INSERT INTO feeds(id,feed_url,title,etag) VALUES(1,?1,'Example','tag')",
            [&feed_url],
        )
        .unwrap();
    drop(connection);
    let services = AppServices::start(
        path,
        dir.path().join("providers.json"),
        dir.path().join("translator.json"),
        dir.path().join("plugins"),
        "local",
        panda_providers::ProviderSettingsMap::new(),
        false,
        30,
        services::ArticleFetchNetwork::default(),
    );
    let (progress, mut updates) = tokio::sync::watch::channel(SyncProgress::Starting);
    let (reply, mut response) = oneshot::channel();
    services.send(Command::Refresh {
        force: false,
        progress: Some(progress),
        reply,
    });
    wait_for_sync_progress(
        &mut updates,
        SyncProgress::RefreshingFeeds {
            completed: 0,
            total: 1,
        },
    )
    .await;
    assert!(matches!(
        response.try_recv(),
        Err(oneshot::error::TryRecvError::Empty)
    ));
    release.send(()).unwrap();
    assert_eq!(
        tokio::time::timeout(std::time::Duration::from_secs(5), &mut response)
            .await
            .unwrap()
            .unwrap()
            .unwrap(),
        0
    );
    assert_eq!(
        *updates.borrow(),
        SyncProgress::RefreshingFeeds {
            completed: 1,
            total: 1
        }
    );
    drop(updates);
    let (progress, updates) = tokio::sync::watch::channel(SyncProgress::Starting);
    drop(updates);
    let (reply, response) = oneshot::channel();
    // A failed single-feed refresh must report its result even without a listener.
    services.send(Command::RefreshFeed {
        id: 999,
        progress: Some(progress),
        reply,
    });
    assert!(
        tokio::time::timeout(std::time::Duration::from_secs(5), response)
            .await
            .unwrap()
            .unwrap()
            .is_err()
    );
    server.join().unwrap();
}
