use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use futures::AsyncReadExt as _;
use http_client::{AsyncBody, HttpClient, HttpRequestExt, RedirectPolicy, Request};

const MAX_FAVICON_BYTES: usize = 2 * 1024 * 1024;
const MAX_PAGE_BYTES: usize = 1024 * 1024;
const MAX_ICON_CANDIDATES: usize = 8;
pub(crate) const FAVICON_RETRY_DELAY: Duration = Duration::from_secs(5 * 60);

/// Empty or malformed provider metadata must not hide a usable feed URL.
pub(crate) fn feed_site_url(site_url: Option<&str>, feed_url: &str) -> Option<url::Url> {
    site_url.and_then(http_url).or_else(|| http_url(feed_url))
}

fn http_url(raw: &str) -> Option<url::Url> {
    let url = url::Url::parse(raw.trim()).ok()?;
    (matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none())
    .then_some(url)
}

pub fn sanitize_host(host: &str) -> String {
    host.chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '.' || ch == '-' {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

/// Fetch feed icons outside the shared service worker pool so slow icon hosts cannot delay sync.
pub async fn fetch_favicon(
    client: Arc<dyn HttpClient>,
    host: &str,
    site_url: &str,
    icons_dir: &Path,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(icons_dir).map_err(|e| e.to_string())?;
    let safe = sanitize_host(host);
    let path = icons_dir.join(format!("{safe}.png"));
    if path.is_file() {
        return Ok(path);
    }

    let site_url =
        http_url(site_url).ok_or_else(|| "site URL is not a valid HTTP(S) URL".to_owned())?;
    let bytes = discover_icon(client.as_ref(), &site_url).await?;

    let tmp = icons_dir.join(format!("{safe}.png.part"));
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    match std::fs::rename(&tmp, &path) {
        Ok(()) => Ok(path),
        // Another request for the same host may have won the race to publish the icon.
        Err(_) if path.is_file() => {
            let _ = std::fs::remove_file(tmp);
            Ok(path)
        }
        Err(error) => {
            let _ = std::fs::remove_file(tmp);
            Err(error.to_string())
        }
    }
}

/// The conventional URL stays the fast path. If it fails, use the site's own
/// declarations (including its CDN), without sending subscriptions to an icon service.
async fn discover_icon(client: &dyn HttpClient, site: &url::Url) -> Result<Vec<u8>, String> {
    let mut attempted = std::collections::HashSet::new();
    let root_icon = site.join("/favicon.ico").map_err(|e| e.to_string())?;
    attempted.insert(root_icon.to_string());
    let mut last_error = match download_icon(client, &root_icon).await {
        Ok(bytes) => return Ok(bytes),
        Err(error) => error,
    };
    let root = site.join("/").map_err(|e| e.to_string())?;
    let mut pages = vec![site.clone()];
    if root != *site {
        pages.push(root);
    }
    for page in pages {
        let (html, final_url) = match download_resource(client, &page, MAX_PAGE_BYTES).await {
            Ok(result) => result,
            Err(error) => {
                last_error = error;
                continue;
            }
        };
        let mut candidates = icon_candidates(&String::from_utf8_lossy(&html), &final_url);
        // A page redirect may have moved the website to a different origin.
        if let Ok(icon) = final_url.join("/favicon.ico") {
            candidates.push(icon);
        }
        for candidate in candidates {
            if !attempted.insert(candidate.to_string()) {
                continue;
            }
            match download_icon(client, &candidate).await {
                Ok(bytes) => return Ok(bytes),
                Err(error) => last_error = error,
            }
        }
    }
    Err(format!("no usable favicon found: {last_error}"))
}

fn icon_candidates(html: &str, page: &url::Url) -> Vec<url::Url> {
    let document = scraper::Html::parse_document(html);
    let base_selector = scraper::Selector::parse("base[href]").unwrap();
    let base = document
        .select(&base_selector)
        .next()
        .and_then(|node| page.join(node.value().attr("href")?.trim()).ok())
        .filter(|url| http_url(url.as_str()).is_some())
        .unwrap_or_else(|| page.clone());
    let selector = scraper::Selector::parse("link[href][rel]").unwrap();
    let mut candidates = Vec::new();
    for node in document.select(&selector) {
        let rel = node.value().attr("rel").unwrap_or_default();
        let mut priority = None;
        for token in rel.split_ascii_whitespace() {
            if token.eq_ignore_ascii_case("icon") {
                priority = Some(0);
                break;
            }
            if token.eq_ignore_ascii_case("apple-touch-icon")
                || token.eq_ignore_ascii_case("apple-touch-icon-precomposed")
            {
                priority = Some(1);
            }
        }
        let Some(priority) = priority else { continue };
        let Some(url) = node
            .value()
            .attr("href")
            .filter(|href| !href.trim().is_empty())
            .and_then(|href| base.join(href.trim()).ok())
            .filter(|url| http_url(url.as_str()).is_some() || url.scheme() == "data")
        else {
            continue;
        };
        candidates.push((priority, url));
    }
    candidates.sort_by_key(|(priority, _)| *priority);
    let mut seen = std::collections::HashSet::new();
    candidates
        .into_iter()
        .map(|(_, mut url)| {
            url.set_fragment(None);
            url
        })
        .filter(|url| seen.insert(url.clone()))
        .take(MAX_ICON_CANDIDATES)
        .collect()
}

async fn download_icon(client: &dyn HttpClient, url: &url::Url) -> Result<Vec<u8>, String> {
    let bytes = if url.scheme() == "data" {
        decode_data_icon(url.as_str())?
    } else {
        download_resource(client, url, MAX_FAVICON_BYTES).await?.0
    };
    normalize_icon(&bytes)
}

fn decode_data_icon(url: &str) -> Result<Vec<u8>, String> {
    let (metadata, data) = url
        .strip_prefix("data:")
        .and_then(|value| value.split_once(','))
        .ok_or_else(|| "invalid favicon data URL".to_owned())?;
    if !metadata.to_ascii_lowercase().starts_with("image/") {
        return Err("favicon data URL is not an image".into());
    }
    let mut decoded = Vec::new();
    let mut source = data.as_bytes().iter().copied();
    while let Some(byte) = source.next() {
        decoded.push(if byte == b'%' {
            let high = source.next().and_then(|byte| (byte as char).to_digit(16));
            let low = source.next().and_then(|byte| (byte as char).to_digit(16));
            match (high, low) {
                (Some(high), Some(low)) => (high * 16 + low) as u8,
                _ => return Err("invalid favicon data URL escape".into()),
            }
        } else {
            byte
        });
        if decoded.len() > MAX_FAVICON_BYTES * 2 {
            return Err("favicon data URL exceeds size limit".into());
        }
    }
    if metadata
        .split(';')
        .any(|part| part.eq_ignore_ascii_case("base64"))
    {
        decoded = base64::engine::general_purpose::STANDARD
            .decode(decoded)
            .map_err(|error| format!("invalid favicon base64: {error}"))?;
    }
    if decoded.len() > MAX_FAVICON_BYTES {
        return Err("favicon data URL exceeds size limit".into());
    }
    Ok(decoded)
}

async fn download_resource(
    client: &dyn HttpClient,
    url: &url::Url,
    limit: usize,
) -> Result<(Vec<u8>, url::Url), String> {
    let mut url = url.clone();
    let started = std::time::Instant::now();
    // Follow explicitly so relative declarations resolve against the final page URL.
    for redirects in 0..=5 {
        let remaining = Duration::from_secs(8)
            .checked_sub(started.elapsed())
            .filter(|duration| !duration.is_zero())
            .ok_or_else(|| "favicon request timed out".to_owned())?;
        let request = Request::builder()
            .uri(url.as_str())
            .follow_redirects(RedirectPolicy::NoFollow)
            .timeout(remaining)
            .header(
                "Accept",
                "image/avif,image/webp,image/svg+xml,image/*,text/html;q=0.9,*/*;q=0.8",
            )
            .body(AsyncBody::empty())
            .map_err(|error| error.to_string())?;
        let mut response = client
            .send(request)
            .await
            .map_err(|error| error.to_string())?;
        if matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
            if redirects == 5 {
                return Err("too many favicon redirects".into());
            }
            let target = response
                .headers()
                .get("location")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| url.join(value).ok())
                .filter(|url| http_url(url.as_str()).is_some())
                .ok_or_else(|| "invalid favicon redirect".to_owned())?;
            url = target;
            continue;
        }
        if !response.status().is_success() {
            return Err(format!("favicon request returned {}", response.status()));
        }
        if response
            .headers()
            .get("content-length")
            .and_then(|length| length.to_str().ok())
            .and_then(|length| length.parse::<u64>().ok())
            .is_some_and(|length| length > limit as u64)
        {
            return Err("favicon resource exceeds size limit".into());
        }
        let mut bytes = Vec::new();
        response
            .body_mut()
            .take((limit + 1) as u64)
            .read_to_end(&mut bytes)
            .await
            .map_err(|error| error.to_string())?;
        if bytes.len() > limit {
            return Err("favicon resource exceeds size limit".into());
        }
        if bytes.is_empty() {
            return Err("empty favicon resource".into());
        }
        return Ok((bytes, url));
    }
    unreachable!()
}

fn normalize_icon(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| error.to_string())?;
    if reader.format().is_none() {
        return normalize_svg(bytes);
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let format = reader.format();
    let decoded = match reader.decode() {
        Ok(decoded) => decoded,
        Err(error) => {
            // Some real-world ICOs contain RGB/indexed PNGs. The ICO decoder
            // insists on RGBA, although their embedded PNG is independently valid.
            if format == Some(image::ImageFormat::Ico)
                && let Some(png) = embedded_ico_png(bytes)
            {
                return normalize_icon(png);
            }
            return Err(format!("unsupported favicon image: {error}"));
        }
    };
    let decoded = if decoded.width().max(decoded.height()) > 128 {
        decoded.thumbnail(128, 128)
    } else {
        decoded
    };
    let mut png = std::io::Cursor::new(Vec::new());
    decoded
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|error| format!("could not encode favicon: {error}"))?;
    Ok(png.into_inner())
}

fn embedded_ico_png(bytes: &[u8]) -> Option<&[u8]> {
    if !bytes.starts_with(&[0, 0, 1, 0]) {
        return None;
    }
    let count = u16::from_le_bytes(bytes.get(4..6)?.try_into().ok()?) as usize;
    let directory_end = 6 + count * 16;
    let entries = bytes.get(6..directory_end)?;
    entries
        .chunks_exact(16)
        .filter_map(|entry| {
            let length = u32::from_le_bytes(entry[8..12].try_into().ok()?) as usize;
            let offset = u32::from_le_bytes(entry[12..16].try_into().ok()?) as usize;
            if offset < directory_end {
                return None;
            }
            let png = bytes.get(offset..offset.checked_add(length)?)?;
            if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
                return None;
            }
            let width = if entry[0] == 0 {
                256
            } else {
                u32::from(entry[0])
            };
            let height = if entry[1] == 0 {
                256
            } else {
                u32::from(entry[1])
            };
            Some((width * height, png))
        })
        .max_by_key(|(area, _)| *area)
        .map(|(_, png)| png)
}

fn normalize_svg(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut options = resvg::usvg::Options::default();
    // Remote SVGs must never read local files through <image href>.
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);
    let tree = resvg::usvg::Tree::from_data(bytes, &options)
        .map_err(|error| format!("unsupported favicon image: {error}"))?;
    let size = tree.size();
    let scale = 128.0 / size.width().max(size.height());
    let width = (size.width() * scale).round().max(1.0) as u32;
    let height = (size.height() * scale).round().max(1.0) as u32;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| "could not allocate favicon image".to_owned())?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().map_err(|error| error.to_string())
}

pub(crate) fn host_from_url(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(trimmed);
    let host = rest.split(['/', '?', '#']).next()?.trim();
    let host = host.split('@').next_back()?.trim();
    (!host.is_empty()).then_some(host)
}

pub(crate) fn local_favicon_path(icons_dir: &Path, host: &str) -> Option<PathBuf> {
    let path = icons_dir.join(format!("{}.png", sanitize_host(host)));
    path.is_file().then_some(path)
}

#[cfg(any(not(target_os = "macos"), test))]
pub(crate) fn feed_host(site_url: Option<&str>, feed_url: &str) -> Option<String> {
    let url = feed_site_url(site_url, feed_url)?;
    host_from_url(url.as_str()).map(str::to_owned)
}
