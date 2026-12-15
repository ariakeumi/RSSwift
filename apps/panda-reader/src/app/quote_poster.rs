//! Portable quote poster rendering.

use base64::Engine as _;

const POSTER_WIDTH: u32 = 1080;
static POSTER_FONT_DB: std::sync::OnceLock<std::sync::Arc<resvg::usvg::fontdb::Database>> =
    std::sync::OnceLock::new();

pub(crate) fn png(
    quote: &str,
    title: &str,
    source: &str,
    url: Option<&str>,
    context_html: &str,
    feed_icon: Option<&[u8]>,
    palette: PosterPalette,
) -> Result<Vec<u8>, String> {
    let (before, after) = context_around_selection(context_html, quote);
    let svg = poster_svg(
        quote, title, source, url, &before, &after, feed_icon, palette,
    )?;
    render_svg_png(&svg)
}

#[derive(Clone, Copy)]
pub(crate) struct PosterPalette {
    pub(crate) background: u32,
    pub(crate) foreground: u32,
    pub(crate) accent: u32,
    pub(crate) muted: u32,
    pub(crate) border: u32,
}

fn render_svg_png(svg: &str) -> Result<Vec<u8>, String> {
    let mut options = resvg::usvg::Options::default();
    options.font_family = "Noto Sans SC".to_owned();
    options.fontdb = POSTER_FONT_DB
        .get_or_init(|| {
            let mut fonts = resvg::usvg::fontdb::Database::new();
            fonts.load_font_data(include_bytes!("../../assets/fonts/NotoSansSC-VF.ttf").to_vec());
            std::sync::Arc::new(fonts)
        })
        .clone();
    let tree = resvg::usvg::Tree::from_data(svg.as_bytes(), &options)
        .map_err(|error| format!("Could not lay out poster: {error}"))?;
    let size = tree.size().to_int_size();
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size.width(), size.height())
        .ok_or_else(|| "Could not allocate poster image".to_owned())?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut pixmap.as_mut(),
    );
    pixmap
        .encode_png()
        .map_err(|error| format!("Could not encode poster: {error}"))
}

fn poster_svg(
    quote: &str,
    title: &str,
    source: &str,
    url: Option<&str>,
    before: &str,
    after: &str,
    feed_icon: Option<&[u8]>,
    palette: PosterPalette,
) -> Result<String, String> {
    let before_lines = fit_context_lines(wrap_text(before, 20.0), true);
    let quote_lines = wrap_text(quote, 18.0);
    let after_lines = fit_context_lines(wrap_text(after, 20.0), false);
    let before_start = 330_u32;
    let before_height = before_lines.len() as u32 * 62;
    let quote_start = before_start + before_height + if before_lines.is_empty() { 80 } else { 30 };
    let quote_line_height = 68_u32;
    let after_start = quote_start + quote_lines.len() as u32 * quote_line_height + 30;
    let after_height = after_lines.len() as u32 * 62;
    let body_end = after_start + after_height;
    let footer_top = (body_end + 150).max(1160);
    let height = footer_top + 280;
    let font = "Noto Sans SC";
    let app_icon_data = base64::engine::general_purpose::STANDARD
        .encode(include_bytes!("../../assets/app-icon.png"));
    let background = color_hex(palette.background);
    let foreground = color_hex(palette.foreground);
    let accent = color_hex(palette.accent);
    let muted = color_hex(palette.muted);
    let border = color_hex(palette.border);
    let render_width = POSTER_WIDTH;
    let render_height = height;
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{render_width}" height="{render_height}" viewBox="0 0 {POSTER_WIDTH} {height}">
<rect width="100%" height="100%" fill="{background}"/>
<image x="120" y="118" width="42" height="42" preserveAspectRatio="xMidYMid meet" href="data:image/png;base64,{app_icon_data}"/>
<text x="178" y="151" fill="{accent}" stroke="{accent}" stroke-width="0.3" paint-order="stroke fill" font-size="23" font-weight="800" letter-spacing="3" font-family="{font}">PANDA READER · BAMBOO LEAF</text>
"##,
    );
    for (index, line) in before_lines.iter().enumerate() {
        svg.push_str(&format!(
            "<text x=\"120\" y=\"{}\" fill=\"{muted}\" stroke=\"{muted}\" stroke-width=\"0.35\" paint-order=\"stroke fill\" font-size=\"42\" font-weight=\"700\" font-family=\"{font}\">{}</text>\n",
            before_start + index as u32 * 62,
            xml_escape(line),
        ));
    }
    for (index, line) in quote_lines.iter().enumerate() {
        svg.push_str(&format!(
            "<text x=\"120\" y=\"{}\" fill=\"{foreground}\" stroke=\"{foreground}\" stroke-width=\"0.7\" paint-order=\"stroke fill\" font-size=\"40\" font-weight=\"900\" font-family=\"{font}\">{}</text>\n",
            quote_start + index as u32 * quote_line_height,
            xml_escape(line),
        ));
    }
    for (index, line) in after_lines.iter().enumerate() {
        svg.push_str(&format!(
            "<text x=\"120\" y=\"{}\" fill=\"{muted}\" stroke=\"{muted}\" stroke-width=\"0.35\" paint-order=\"stroke fill\" font-size=\"42\" font-weight=\"700\" font-family=\"{font}\">{}</text>\n",
            after_start + index as u32 * 62,
            xml_escape(line),
        ));
    }

    let qr_left = 850.0_f32;
    let qr = url
        .filter(|url| !url.trim().is_empty())
        .map(|url| qrcodegen::QrCode::encode_text(url, qrcodegen::QrCodeEcc::Medium))
        .transpose()
        .map_err(|_| "Article link is too long for a QR code".to_owned())?;
    svg.push_str(&format!(
        r##"<line x1="96" y1="{footer_top}" x2="984" y2="{footer_top}" stroke="{border}" stroke-width="2"/>
"##,
    ));
    let text_x = if let Some(icon) = feed_icon {
        let icon_data = base64::engine::general_purpose::STANDARD.encode(icon);
        svg.push_str(&format!(
            r##"<defs><clipPath id="feed-icon"><circle cx="156" cy="{}" r="36"/></clipPath></defs>
<image x="120" y="{}" width="72" height="72" preserveAspectRatio="xMidYMid slice" href="data:image/png;base64,{icon_data}" clip-path="url(#feed-icon)"/>
"##,
            footer_top + 106,
            footer_top + 70,
        ));
        220
    } else {
        120
    };
    let footer_text_width = ((qr_left - text_x as f32 - 28.0) / 23.0).max(1.0);
    let feed_lines = fit_text_lines(source, footer_text_width, 1);
    let title_lines = fit_text_lines(title, footer_text_width, 2);
    svg.push_str(&format!(
        r##"<text x="{text_x}" y="{}" fill="{foreground}" stroke="{foreground}" stroke-width="0.5" paint-order="stroke fill" font-size="32" font-weight="800" font-family="{font}">{}</text>
<text x="{text_x}" y="{}" fill="{foreground}" stroke="{foreground}" stroke-width="0.3" paint-order="stroke fill" font-size="23" font-weight="700" font-family="{font}">{}</text>
<text x="{text_x}" y="{}" fill="{muted}" stroke="{muted}" stroke-width="0.3" paint-order="stroke fill" font-size="23" font-weight="700" font-family="{font}">{}</text>
"##,
        footer_top + 89,
        xml_escape(feed_lines.first().map(String::as_str).unwrap_or("")),
        footer_top + 128,
        xml_escape(title_lines.first().map(String::as_str).unwrap_or("")),
        footer_top + 158,
        xml_escape(title_lines.get(1).map(String::as_str).unwrap_or("")),
    ));
    if let Some(qr) = qr {
        let qr_size = 128.0_f32;
        let quiet_zone = 12.0_f32;
        let module_count = qr.size() as f32;
        let module_size = qr_size / module_count;
        let qr_x = 862.0_f32;
        let qr_y = footer_top as f32 + 36.0;
        svg.push_str(&format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"10\" fill=\"{background}\" stroke=\"{border}\" stroke-width=\"2\"/>\n<path fill=\"{foreground}\" d=\"",
            qr_x - quiet_zone,
            qr_y - quiet_zone,
            qr_size + quiet_zone * 2.0,
            qr_size + quiet_zone * 2.0,
        ));
        for y in 0..qr.size() {
            for x in 0..qr.size() {
                if qr.get_module(x, y) {
                    let x = qr_x + x as f32 * module_size;
                    let y = qr_y + y as f32 * module_size;
                    svg.push_str(&format!(
                        "M{x:.2} {y:.2}h{module_size:.2}v{module_size:.2}h-{module_size:.2}z"
                    ));
                }
            }
        }
        svg.push_str("\"/>\n");
    }
    svg.push_str("</svg>");
    Ok(svg)
}

fn context_around_selection(html: &str, selected_text: &str) -> (String, String) {
    if html.trim().is_empty() || selected_text.trim().is_empty() {
        return (String::new(), String::new());
    }
    let fragment = scraper::Html::parse_fragment(html);
    let content = fragment.root_element().text().collect::<Vec<_>>().join(" ");
    let content = content.split_whitespace().collect::<Vec<_>>().join(" ");
    let selection = selected_text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if selection.is_empty() {
        return (String::new(), String::new());
    }
    let Some(start) = content.find(&selection) else {
        return (String::new(), String::new());
    };
    let end = start + selection.len();
    let before = content[..start]
        .chars()
        .rev()
        .take(76)
        .collect::<String>()
        .chars()
        .rev()
        .collect::<String>();
    let after = content[end..].chars().take(76).collect::<String>();
    (
        if before.trim().is_empty() {
            String::new()
        } else {
            before.trim().to_owned()
        },
        if after.trim().is_empty() {
            String::new()
        } else {
            after.trim().to_owned()
        },
    )
}

fn fit_context_lines(mut lines: Vec<String>, keep_end: bool) -> Vec<String> {
    if lines.len() <= 2 {
        return lines;
    }
    if keep_end {
        lines.drain(..lines.len() - 2);
    } else {
        lines.truncate(2);
    }
    lines
}

fn wrap_text(text: &str, max_width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut width = 0.0;
    for character in text
        .split_whitespace()
        .flat_map(|word| word.chars().chain([' ']))
    {
        let char_width = if character.is_ascii() { 0.52 } else { 1.0 };
        if width + char_width > max_width && !current.is_empty() {
            lines.push(current.trim_end().to_owned());
            current.clear();
            width = 0.0;
        }
        current.push(character);
        width += char_width;
    }
    let last = current.trim_end();
    if !last.is_empty() {
        lines.push(last.to_owned());
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn fit_text_lines(text: &str, max_width: f32, max_lines: usize) -> Vec<String> {
    let mut lines = wrap_text(text, max_width);
    if lines.len() <= max_lines {
        return lines;
    }
    lines.truncate(max_lines);
    if let Some(last) = lines.last_mut() {
        while !last.is_empty() && estimated_text_width(&format!("{last}…")) > max_width {
            last.pop();
        }
        last.push('…');
    }
    lines
}

fn estimated_text_width(text: &str) -> f32 {
    text.chars()
        .map(|character| if character.is_ascii() { 0.52 } else { 1.0 })
        .sum()
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn color_hex(color: u32) -> String {
    format!("#{color:06x}")
}

#[cfg(test)]
mod tests {
    use super::{PosterPalette, fit_text_lines, poster_svg, wrap_text};

    const BAMBOO_PALETTE: PosterPalette = PosterPalette {
        background: 0xffffff,
        foreground: 0x202a36,
        accent: 0x52775d,
        muted: 0x6b776f,
        border: 0xcbd3dc,
    };

    #[test]
    fn poster_escapes_article_text_and_embeds_qr_for_url() {
        let svg = poster_svg(
            "<hello & goodbye>",
            "A title",
            "A source",
            Some("https://example.com/a"),
            "faded context before",
            "faded context after",
            None,
            BAMBOO_PALETTE,
        )
        .expect("poster svg should be generated");
        assert!(svg.contains("&lt;hello &amp; goodbye&gt;"));
        assert!(svg.contains("fill=\"#6b776f\""));
        assert!(svg.contains("<path fill=\"#202a36\""));
        assert!(svg.contains("width=\"152\""));
        assert!(svg.contains("font-family=\"Noto Sans SC\""));
        assert!(svg.contains("font-weight=\"900\""));
        let logo_at = svg
            .find("<image x=\"120\" y=\"118\"")
            .expect("Reader logo should be in the header");
        let brand_at = svg.find("PANDA READER · BAMBOO LEAF").unwrap();
        assert!(logo_at < brand_at);
        assert!(!svg.contains("id=\"feed-icon\""));
        assert!(svg.contains("<text x=\"120\""));
    }

    #[test]
    fn poster_wraps_cjk_and_keeps_short_quotes_on_one_line() {
        assert_eq!(wrap_text("A short quote", 25.0), ["A short quote"]);
        assert!(wrap_text(&"字".repeat(60), 25.0).len() > 1);
    }

    #[test]
    fn poster_colors_follow_the_selected_theme_palette() {
        let palette = PosterPalette {
            background: 0x1e1e2e,
            foreground: 0xcdd6f4,
            accent: 0x89b4fa,
            muted: 0x9399b2,
            border: 0x45475a,
        };
        let svg = poster_svg(
            "quote", "title", "source", None, "before", "after", None, palette,
        )
        .expect("poster svg should be generated");

        assert!(svg.contains("fill=\"#1e1e2e\""));
        assert!(svg.contains("fill=\"#cdd6f4\""));
        assert!(svg.contains("fill=\"#89b4fa\""));
        assert!(svg.contains("fill=\"#9399b2\""));
        assert!(svg.contains("stroke=\"#45475a\""));
    }

    #[test]
    fn footer_title_is_limited_to_two_lines_and_ellipsized() {
        let lines = fit_text_lines(&"标题".repeat(40), 10.0, 2);
        assert_eq!(lines.len(), 2);
        assert!(lines[1].ends_with('…'));
        assert!(
            lines
                .iter()
                .all(|line| super::estimated_text_width(line) <= 10.0)
        );
    }

    #[test]
    fn poster_renders_as_a_png_image() {
        let svg = poster_svg(
            "中国铁路西安局集团有限公司联合安康市文旅局推出高铁文旅优惠活动",
            "新线开通，坐高铁享景区优惠！",
            "中国铁路",
            Some("https://example.com/article"),
            "又有浸润岁月的人文古迹，一起来看看吧。",
            "即日起至2026年12月31日，安康市所辖景区均可享受优惠。",
            Some(include_bytes!("../../assets/app-icon.png")),
            BAMBOO_PALETTE,
        )
        .expect("poster svg should be generated");
        let icon_at = svg.find("id=\"feed-icon\"").unwrap();
        let source_at = svg.rfind("中国铁路").unwrap();
        assert!(icon_at < source_at);
        assert!(svg.contains("<text x=\"220\""));
        let png = super::render_svg_png(&svg).expect("poster should render to png");
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    }

    #[test]
    fn selected_quote_gets_nearby_article_context() {
        let (before, after) = super::context_around_selection(
            "<p>前面的灰色上下文</p><p>突出显示的内容</p><p>后面的灰色上下文</p>",
            "突出显示的内容",
        );
        assert!(before.contains("前面的灰色上下文"));
        assert!(after.contains("后面的灰色上下文"));
    }
}
