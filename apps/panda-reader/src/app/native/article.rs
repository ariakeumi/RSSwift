use crate::services::{TRANSLATION_MARKER_END, TRANSLATION_MARKER_START};
use scraper::{ElementRef, Html};
use serde::Serialize;
use url::Url;

#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    #[default]
    Paragraph,
    Heading,
    Caption,
    Code,
    Table,
    Rule,
    Image,
}

#[derive(Default, Serialize)]
pub(super) struct Block {
    kind: Kind,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    runs: Vec<Run>,
    #[serde(skip_serializing_if = "Option::is_none")]
    image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    alt: Option<String>,
    #[serde(skip_serializing_if = "is_zero")]
    level: usize,
    #[serde(skip_serializing_if = "is_zero")]
    indent: usize,
    #[serde(skip_serializing_if = "is_zero")]
    quote: usize,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    translated: bool,
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}

#[derive(Serialize)]
struct Run {
    text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    link: Option<String>,
    #[serde(skip_serializing_if = "is_zero")]
    style: usize,
}

#[derive(Clone, Copy, Default)]
struct Format<'a> {
    kind: Kind,
    level: usize,
    indent: usize,
    quote: usize,
    style: usize,
    link: Option<&'a str>,
}

#[derive(Default)]
struct ArticleBuilder {
    base: Option<Url>,
    blocks: Vec<Block>,
    runs: Vec<Run>,
    space: bool,
    translated: bool,
}

pub(super) fn article_blocks(html: &str, referer: Option<&str>) -> Vec<Block> {
    let document = Html::parse_fragment(html);
    let mut builder = ArticleBuilder {
        base: referer.and_then(|url| Url::parse(url).ok()),
        ..Default::default()
    };
    builder.children(document.root_element(), Format::default());
    builder.flush(Format::default());
    builder.blocks
}

impl ArticleBuilder {
    fn url(&self, raw: Option<&str>) -> Option<String> {
        let url = Url::options()
            .base_url(self.base.as_ref())
            .parse(raw?)
            .ok()?;
        matches!(url.scheme(), "http" | "https").then(|| url.into())
    }

    fn block(&self, format: Format<'_>) -> Block {
        Block {
            kind: format.kind,
            level: format.level,
            indent: format.indent,
            quote: format.quote,
            translated: self.translated,
            ..Block::default()
        }
    }

    fn flush(&mut self, format: Format<'_>) {
        self.space = false;
        if !self.runs.is_empty() {
            let mut block = self.block(format);
            block.runs = std::mem::take(&mut self.runs);
            self.blocks.push(block);
        }
    }

    fn append(&mut self, text: &str, format: Format<'_>) {
        if let Some(run) = self.runs.last_mut()
            && run.style == format.style
            && run.link.as_deref() == format.link
        {
            run.text.push_str(text);
        } else {
            self.runs.push(Run {
                text: text.to_owned(),
                style: format.style,
                link: format.link.map(str::to_owned),
            });
        }
    }

    fn text(&mut self, text: &str, format: Format<'_>) {
        if matches!(format.kind, Kind::Code) {
            self.append(text, format);
            return;
        }

        let collapsible = |ch: char| matches!(ch, ' ' | '\n' | '\r' | '\t' | '\x0c');
        for (index, word) in text.split(collapsible).enumerate() {
            self.space |= index > 0;
            if word.is_empty() {
                continue;
            }
            if self.space && !self.runs.is_empty() {
                self.append(" ", format);
            }
            self.space = false;
            self.append(word, format);
        }
    }

    fn children(&mut self, element: ElementRef<'_>, format: Format<'_>) {
        for child in element.children() {
            if let Some(text) = child.value().as_text() {
                self.text(text, format);
            } else if let Some(child) = ElementRef::wrap(child) {
                self.element(child, format);
            }
        }
    }

    fn element(&mut self, element: ElementRef<'_>, mut format: Format<'_>) {
        let tag = element.value().name();
        match tag {
            "p" => {
                if let Some(marker) = element.first_child().and_then(|node| {
                    (node.next_sibling().is_none())
                        .then_some(node.value().as_text())
                        .flatten()
                }) {
                    if matches!(
                        marker.trim(),
                        TRANSLATION_MARKER_START | TRANSLATION_MARKER_END
                    ) {
                        self.flush(format);
                        self.translated = marker.trim() == TRANSLATION_MARKER_START;
                        return;
                    }
                }
            }
            "b" | "strong" => format.style |= 1,
            "i" | "em" => format.style |= 2,
            "code" => format.style |= 4,
            "sup" => format.style |= 8,
            "sub" => format.style |= 16,
            "a" => {
                let link = self.url(element.value().attr("href"));
                self.children(
                    element,
                    Format {
                        link: link.as_deref(),
                        ..format
                    },
                );
                return;
            }
            "br" => {
                self.space = false;
                self.append("\u{2028}", format);
                return;
            }
            "img" => {
                if let Some(url) = self.url(element.value().attr("src")) {
                    self.flush(format);
                    let mut block = self.block(Format {
                        kind: Kind::Image,
                        ..format
                    });
                    block.image = Some(url);
                    block.alt = element
                        .value()
                        .attr("alt")
                        .filter(|alt| !alt.is_empty())
                        .map(str::to_owned);
                    self.blocks.push(block);
                } else if let Some(alt) = element.value().attr("alt") {
                    self.text(alt, format);
                }
                return;
            }
            "hr" => {
                self.flush(format);
                self.blocks.push(self.block(Format {
                    kind: Kind::Rule,
                    ..format
                }));
                return;
            }
            "ul" | "ol" => {
                self.flush(format);
                let item_format = Format {
                    indent: format.indent + 1,
                    ..format
                };
                for (index, item) in element.child_elements().enumerate() {
                    if item.value().name() == "li" {
                        let prefix = if tag == "ol" {
                            format!("{}. ", index + 1)
                        } else {
                            "• ".into()
                        };
                        self.append(&prefix, item_format);
                    }
                    self.children(item, item_format);
                    self.flush(item_format);
                }
                return;
            }
            "tr" => {
                self.flush(format);
                format.kind = Kind::Table;
                for (index, cell) in element.child_elements().enumerate() {
                    if index > 0 {
                        self.append("  │  ", format);
                    }
                    let mut cell_format = format;
                    if cell.value().name() == "th" {
                        cell_format.style |= 1;
                    }
                    self.children(cell, cell_format);
                    self.space = false;
                }
                self.flush(format);
                return;
            }
            _ => {}
        }

        if matches!(format.kind, Kind::Table) && matches!(tag, "p" | "blockquote" | "pre") {
            self.children(element, format);
            self.space = true;
            return;
        }
        let block = matches!(
            tag,
            "p" | "figure"
                | "figcaption"
                | "blockquote"
                | "pre"
                | "li"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
        );
        if block {
            // Keep a list marker that precedes a paragraph in the same block.
            if tag != "p" || format.indent == 0 {
                self.flush(format);
            }
            match tag {
                "blockquote" => format.quote += 1,
                "figcaption" => format.kind = Kind::Caption,
                "pre" => format.kind = Kind::Code,
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    format.kind = Kind::Heading;
                    format.level = (tag.as_bytes()[1] - b'0').into();
                }
                _ => {}
            }
        }
        self.children(element, format);
        if block {
            self.flush(format);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, to_value};

    #[test]
    fn preserves_inline_styles_links_and_translation() {
        let body = format!(
            "<h2>Heading</h2><p>Hello <strong>world</strong><br>Next</p>\
             <p>{TRANSLATION_MARKER_START}</p><p><a href='../more'>More</a></p>\
             <p>{TRANSLATION_MARKER_END}</p><img src='picture.png' alt='Diagram'>"
        );
        let blocks = article_blocks(&body, Some("https://example.org/articles/page"));
        assert_eq!(
            to_value(blocks).unwrap(),
            json!([
                {"kind":"heading", "level":2, "runs":[{"text":"Heading"}]},
                {"kind":"paragraph", "runs":[{"text":"Hello"},{"text":" world","style":1},{"text":"\u{2028}Next"}]},
                {"kind":"paragraph", "translated":true, "runs":[{"text":"More","link":"https://example.org/more"}]},
                {"kind":"image", "alt":"Diagram", "image":"https://example.org/articles/picture.png"}
            ])
        );
    }

    #[test]
    fn preserves_nested_lists_literal_code_and_table_cells() {
        let blocks = article_blocks(
            "<ol><li><p>First</p><ul><li>Nested</li></ul></li><li>Second</li></ol>\
             <pre><code>  indent\n  again</code></pre>\
             <table><tr><th>City</th><td><p>New York</p></td></tr></table>",
            None,
        );
        assert_eq!(
            to_value(blocks).unwrap(),
            json!([
                {"kind":"paragraph","indent":1,"runs":[{"text":"1. First"}]},
                {"kind":"paragraph","indent":2,"runs":[{"text":"• Nested"}]},
                {"kind":"paragraph","indent":1,"runs":[{"text":"2. Second"}]},
                {"kind":"code","runs":[{"text":"  indent\n  again","style":4}]},
                {"kind":"table","runs":[{"text":"City","style":1},{"text":"  │  New York"}]}
            ])
        );
    }
}
