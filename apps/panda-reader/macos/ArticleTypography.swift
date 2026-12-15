import AppKit

struct ArticleTypography: Equatable {
    let serif: Bool
    let size: CGFloat
    let titleSize: CGFloat
    let width: CGFloat
    let lineHeight: CGFloat
    let spacing: CGFloat

    init(_ preferences: Preferences) {
        serif = preferences.readerFontFamily == "serif"
        size = preferences.articleBodyFontSize
        titleSize = preferences.articleTitleFontSize
        width = preferences.readerContentWidth.readerValue(in: 400...1100)
        lineHeight = preferences.readerLineHeight.readerValue(in: 1.15...2.5)
        spacing = preferences.readerParagraphSpacing.readerValue(in: 0.25...3)
    }

    func title(_ title: String, metadata: String, into text: NSMutableAttributedString) {
        let heading = NSMutableParagraphStyle()
        heading.paragraphSpacing = titleSize * 0.2
        text.append(NSAttributedString(string: title + "\n", attributes: [
            .font: font(size: titleSize, bold: true),
            .foregroundColor: ReadingPalette.title, .paragraphStyle: heading,
        ]))
        let byline = NSMutableParagraphStyle()
        byline.paragraphSpacing = 32
        text.append(NSAttributedString(string: metadata + "\n", attributes: [
            .font: NSFont.systemFont(ofSize: 14),
            .foregroundColor: ReadingPalette.bodyMuted, .paragraphStyle: byline,
        ]))
    }

    struct Style: Hashable {
        let kind: ArticleBlock.Kind
        let level, indent, quote, inline: Int
        let translated: Bool

        init(_ block: ArticleBlock, inline: Int = 0) {
            kind = block.kind
            level = block.level ?? 2
            indent = block.indent ?? 0
            quote = block.quote ?? 0
            translated = block.translated == true
            self.inline = inline
        }
    }

    func attributes(for block: Style) -> [NSAttributedString.Key: Any] {
        let style = block.inline
        let heading = block.kind == .heading
        let bold = heading || style & 1 != 0
        let code = block.kind == .code || style & 4 != 0
        let muted = block.translated || block.kind == .caption || block.kind == .rule || block.quote > 0
        let pointSize = heading ? size * max(1.15, 1.7 - CGFloat(block.level) * 0.10)
            : block.kind == .caption ? 13 : code ? size * 0.87 : size
        let paragraph = NSMutableParagraphStyle()
        paragraph.lineHeightMultiple = heading ? 1.15 : lineHeight
        paragraph.paragraphSpacing = block.kind == .table ? size * 0.22 : size * spacing
        paragraph.paragraphSpacingBefore = heading ? size * 0.8 : 0
        paragraph.headIndent = size * CGFloat(min(8, block.indent + block.quote))
        paragraph.firstLineHeadIndent = paragraph.headIndent
        if block.translated {
            paragraph.headIndent += size * 0.8
            paragraph.firstLineHeadIndent = paragraph.headIndent
        }

        let color = if code || (!muted && bold) {
            ReadingPalette.title
        } else if muted {
            ReadingPalette.bodyMuted
        } else {
            ReadingPalette.body
        }
        var attributes: [NSAttributedString.Key: Any] = [
            .font: font(size: pointSize, bold: bold, italic: style & 2 != 0, code: code),
            .foregroundColor: color,
            .paragraphStyle: paragraph,
        ]
        if code { attributes[.backgroundColor] = ReadingPalette.codeBackground }
        if style & 8 != 0 { attributes[.superscript] = 1 }
        if style & 16 != 0 { attributes[.superscript] = -1 }
        return attributes
    }

    private func font(size: CGFloat, bold: Bool = false, italic: Bool = false, code: Bool = false) -> NSFont {
        let weight: NSFont.Weight = bold ? .bold : .regular
        let system = code ? NSFont.monospacedSystemFont(ofSize: size, weight: weight)
            : NSFont.systemFont(ofSize: size, weight: weight)
        var descriptor = system.fontDescriptor
        if serif && !code, let design = descriptor.withDesign(.serif) { descriptor = design }
        if italic { descriptor = descriptor.withSymbolicTraits(descriptor.symbolicTraits.union(.italic)) }
        return NSFont(descriptor: descriptor, size: size) ?? system
    }
}

extension Preferences {
    static let articleTitleSizeRange = 16.0...80.0
    static let articleBodySizeRange = 12.0...40.0

    var articleTitleFontSize: Double {
        get { (readerTitleFontSize ?? articleBodyFontSize * 2).readerValue(in: Self.articleTitleSizeRange) }
        set { readerTitleFontSize = newValue }
    }

    var articleBodyFontSize: Double {
        get { readerFontSize.readerValue(in: Self.articleBodySizeRange) }
        set {
            // Keep the inherited title size when changing the body size for the first time.
            readerTitleFontSize = articleTitleFontSize
            readerFontSize = newValue
        }
    }
}

extension Double {
    fileprivate func readerValue(in limits: ClosedRange<Double>) -> Double {
        isFinite ? min(max(self, limits.lowerBound), limits.upperBound) : limits.lowerBound
    }
}
