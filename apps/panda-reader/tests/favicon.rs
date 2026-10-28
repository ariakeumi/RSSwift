#![allow(dead_code)]

#[path = "../src/services/favicon.rs"]
mod favicon;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use futures::future::BoxFuture;
use gpui_kit::gpui::http_client::{AsyncBody, HttpClient, Request, Response};

#[derive(Default)]
struct TestClient {
    routes: HashMap<String, (u16, Vec<u8>, Option<String>)>,
    requested: Mutex<Vec<String>>,
}

impl TestClient {
    fn route(mut self, url: &str, status: u16, body: impl Into<Vec<u8>>) -> Self {
        self.routes.insert(url.into(), (status, body.into(), None));
        self
    }

    fn redirect(mut self, from: &str, to: &str) -> Self {
        self.routes
            .insert(from.into(), (302, vec![], Some(to.into())));
        self
    }
}

impl HttpClient for TestClient {
    fn user_agent(&self) -> Option<&gpui_kit::gpui::http_client::http::HeaderValue> {
        None
    }

    fn proxy(&self) -> Option<&url::Url> {
        None
    }

    fn send(
        &self,
        request: Request<AsyncBody>,
    ) -> BoxFuture<'static, anyhow::Result<Response<AsyncBody>>> {
        let url = request.uri().to_string();
        self.requested.lock().unwrap().push(url.clone());
        let (status, body, location) =
            self.routes
                .get(&url)
                .cloned()
                .unwrap_or((404, vec![], None));
        Box::pin(async move {
            let mut response = Response::builder().status(status);
            if let Some(location) = location {
                response = response.header("location", location);
            }
            Ok(response.body(body.into())?)
        })
    }
}

const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="16"><path fill="red" d="M0 0h32v16H0z"/></svg>"#;

async fn fetch(client: Arc<TestClient>, site: &str) -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let path = favicon::fetch_favicon(client.clone(), "example.com", site, dir.path()).await?;
    let image = image::open(&path).unwrap();
    assert_eq!((image.width(), image.height()), (128, 64));
    assert!(image.to_rgba8().pixels().any(|p| p[0] > 0 && p[3] > 0));
    assert!(!dir.path().join("example.com.png.part").exists());
    let requests = client.requested.lock().unwrap().len();
    assert_eq!(
        favicon::fetch_favicon(client.clone(), "example.com", site, dir.path()).await?,
        path
    );
    assert_eq!(client.requested.lock().unwrap().len(), requests);
    Ok(())
}

#[tokio::test]
async fn root_icon_is_the_fast_path_and_cache_is_reused() {
    let client = Arc::new(TestClient::default().route("https://example.com/favicon.ico", 200, SVG));
    fetch(client.clone(), "https://example.com/blog/")
        .await
        .unwrap();
    assert_eq!(
        *client.requested.lock().unwrap(),
        vec!["https://example.com/favicon.ico"]
    );
}

#[tokio::test]
async fn discovers_relative_and_cdn_icons_and_skips_broken_candidates() {
    let client = Arc::new(TestClient::default()
        .route("https://example.com/blog/", 200, r#"<base href="/assets/"><link rel="apple-touch-icon" href="apple.png"><link rel="SHORTCUT ICON" href="bad.png"><link rel="icon" href="//cdn.example.com/icon.svg?a=1&amp;b=2"><link rel="icon" href="//cdn.example.com/icon.svg?a=1&amp;b=2">"#)
        .route("https://example.com/assets/bad.png", 200, "<html>not an image</html>")
        .route("https://cdn.example.com/icon.svg?a=1&b=2", 200, SVG));
    fetch(client.clone(), "https://example.com/blog/")
        .await
        .unwrap();
    assert_eq!(
        *client.requested.lock().unwrap(),
        vec![
            "https://example.com/favicon.ico",
            "https://example.com/blog/",
            "https://example.com/assets/bad.png",
            "https://cdn.example.com/icon.svg?a=1&b=2"
        ]
    );
}

#[tokio::test]
async fn resolves_icons_against_the_redirected_page() {
    let client = Arc::new(
        TestClient::default()
            .redirect("https://example.com/", "https://www.example.com/blog/")
            .route(
                "https://www.example.com/blog/",
                200,
                r#"<link rel="icon" href="icon.svg">"#,
            )
            .route("https://www.example.com/blog/icon.svg", 200, SVG),
    );
    fetch(client, "https://example.com/").await.unwrap();
}

#[tokio::test]
async fn feed_metadata_pointing_at_rss_falls_back_to_homepage_and_touch_icon() {
    let client = Arc::new(
        TestClient::default()
            .route("https://example.com/blog/rss", 200, "<rss/>")
            .route(
                "https://example.com/",
                200,
                r#"<link rel="apple-touch-icon-precomposed" href="touch.svg">"#,
            )
            .route("https://example.com/touch.svg", 200, SVG),
    );
    fetch(client, "https://example.com/blog/rss").await.unwrap();
}

#[tokio::test]
async fn rejects_oversized_resources_unsafe_urls_and_redirect_loops() {
    let client = Arc::new(TestClient::default()
        .route("https://example.com/favicon.ico", 200, vec![0; 2 * 1024 * 1024 + 1])
        .route("https://example.com/", 200, r#"<link rel="icon" href="file:///tmp/icon.png"><link rel="icon" href="javascript:alert(1)"><link rel="icon" href="https://user:password@example.com/icon"><link rel="icon" href="loop">"#)
        .redirect("https://example.com/loop", "/loop"));
    let dir = tempfile::tempdir().unwrap();
    assert!(
        favicon::fetch_favicon(
            client.clone(),
            "example.com",
            "https://example.com/",
            dir.path()
        )
        .await
        .is_err()
    );
    let requests = client.requested.lock().unwrap();
    assert_eq!(requests.len(), 8);
    assert!(
        requests
            .iter()
            .all(|url| url.starts_with("https://example.com/"))
    );
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn empty_or_invalid_site_metadata_falls_back_to_feed_url() {
    for site in [
        None,
        Some(""),
        Some("  "),
        Some("not a URL"),
        Some("file:///tmp/rss"),
    ] {
        assert_eq!(
            favicon::feed_host(site, "https://EXAMPLE.com:8443/rss"),
            Some("example.com:8443".into())
        );
        assert_eq!(
            favicon::feed_site_url(site, "https://example.com/rss")
                .unwrap()
                .as_str(),
            "https://example.com/rss"
        );
    }
    assert_eq!(
        favicon::feed_host(Some(" https://site.example/ "), "https://feed.example/rss"),
        Some("site.example".into())
    );
    assert!(favicon::feed_host(None, "invalid").is_none());
}

#[tokio::test]
async fn accepts_inline_percent_encoded_and_base64_svg_icons() {
    use base64::Engine as _;
    let encoded: String = SVG.bytes().map(|byte| format!("%{byte:02X}")).collect();
    for data in [
        format!("data:image/svg+xml,{encoded}"),
        format!(
            "data:image/svg+xml;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(SVG)
        ),
    ] {
        let client = Arc::new(TestClient::default().route(
            "https://example.com/",
            200,
            format!(r#"<link rel="icon" href="{data}">"#),
        ));
        fetch(client.clone(), "https://example.com/").await.unwrap();
        assert_eq!(client.requested.lock().unwrap().len(), 2);
    }
}

#[tokio::test]
async fn tolerates_rgb_png_inside_an_ico_container() {
    let image = image::RgbImage::from_pixel(32, 16, image::Rgb([255, 0, 0]));
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).unwrap();
    let png = png.into_inner();
    let mut ico = vec![0, 0, 1, 0, 1, 0, 32, 16, 0, 0, 1, 0, 24, 0];
    ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes());
    ico.extend_from_slice(&png);
    let client = Arc::new(TestClient::default().route("https://example.com/favicon.ico", 200, ico));
    let dir = tempfile::tempdir().unwrap();
    let path = favicon::fetch_favicon(
        client.clone(),
        "example.com",
        "https://example.com/",
        dir.path(),
    )
    .await
    .unwrap();
    assert_eq!(image::open(path).unwrap().to_rgb8(), image);
    assert_eq!(client.requested.lock().unwrap().len(), 1);
}

/// Optional diagnostic against caller-supplied public sites; normal tests stay offline.
#[tokio::test]
#[ignore]
async fn live_favicon_discovery() {
    use futures::{StreamExt, stream};
    let sites = std::env::var("PANDA_FAVICON_TEST_URLS")
        .expect("set PANDA_FAVICON_TEST_URLS to newline-separated site URLs");
    let client: Arc<dyn HttpClient> =
        Arc::new(reqwest_client::ReqwestClient::user_agent("PandaReader/0.1").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let results: Vec<_> = stream::iter(sites.lines().filter(|line| !line.is_empty()).map(|site| {
        let client = client.clone();
        let path = dir.path().to_owned();
        async move {
            let host = favicon::feed_host(None, site).unwrap();
            let result = favicon::fetch_favicon(client, &host, site, &path).await;
            println!(
                "{site}: {}",
                result
                    .as_ref()
                    .map(|_| "OK".to_owned())
                    .unwrap_or_else(|e| e.clone())
            );
            result
        }
    }))
    .buffer_unordered(8)
    .collect()
    .await;
    println!(
        "Recovered {}/{} icons",
        results.iter().filter(|result| result.is_ok()).count(),
        results.len()
    );
    assert!(results.iter().all(|result| result.is_ok()));
}
