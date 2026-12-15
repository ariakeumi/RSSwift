import ImageIO
import SwiftUI

struct ArticlePage: NSViewRepresentable {
    let article: Article
    let preferences: Preferences
    let translated: Bool
    let findQuery: String
    let findBackwards: Bool
    let findRequest: Int
    let openLink: (URL) -> Void
    let progress: (Double) -> Void
    let quote: (String) -> Void
    let previewImage: (URL) -> Void

    func makeCoordinator() -> Coordinator { Coordinator(parent: self) }

    func makeNSView(context: Context) -> NSScrollView {
        let view = ArticleScrollView()
        let text = ArticleTextView(usingTextLayoutManager: true)
        text.isEditable = false
        text.isSelectable = true
        text.isRichText = true
        text.drawsBackground = false
        text.linkTextAttributes = [
            .foregroundColor: ReadingPalette.link,
            .underlineStyle: NSUnderlineStyle.single.rawValue,
        ]
        text.selectedTextAttributes = [.backgroundColor: ReadingPalette.textSelection]
        text.isVerticallyResizable = true
        text.autoresizingMask = .width
        text.minSize = .zero
        text.maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        text.textContainer?.widthTracksTextView = true
        text.textContainer?.lineFragmentPadding = 0
        text.textContainerInset = ArticleTextView.minimumTextInset
        text.delegate = context.coordinator
        text.onImage = { [weak coordinator = context.coordinator] url in coordinator?.parent.previewImage(url) }
        view.hasVerticalScroller = true
        view.scrollerStyle = .overlay
        view.backgroundColor = ReadingPalette.pageBackground
        view.documentView = text
        context.coordinator.observe(view)
        return view
    }

    func updateNSView(_ view: NSScrollView, context: Context) {
        guard let view = view as? ArticleScrollView, let text = view.documentView as? ArticleTextView else { return }
        context.coordinator.update(self, view: view, text: text)
    }

    static func dismantleNSView(_ view: NSScrollView, coordinator: Coordinator) {
        coordinator.stopObserving()
    }

    @MainActor
    final class Coordinator: NSObject, NSTextViewDelegate {
        var parent: ArticlePage
        private var document: Document?
        private var findRequest = 0
        private var lastQuery = ""
        private var lastMatch: NSRange?
        private var images: [ImageSlot] = []
        private var imageOffsets: [URL: [ImageSlot]] = [:]
        private var imageTasks: [URL: Task<Void, Never>] = [:]
        private var imageCache: [URL: NSImage] = [:]
        private var unavailableImages: Set<URL> = []
        private var viewportTask: Task<Void, Never>?
        private var restoreTask: Task<Void, Never>?
        private var lastProgress: Double?
        private var restoring = false
        private var needsRestore = false

        init(parent: ArticlePage) { self.parent = parent }

        private struct Document: Equatable {
            let id: Int64
            let blocks: [ArticleBlock]
            let title: String
            let feed: String
            let author: String?
            let publishedAt: String?
            let typography: ArticleTypography
        }

        private struct ImageSlot {
            let offset: Int
            let attachment: ArticleImageAttachment
        }

        fileprivate func update(_ page: ArticlePage, view: ArticleScrollView, text: ArticleTextView) {
            parent = page
            let summary = page.article.summary
            let next = Document(
                id: summary.id, blocks: page.article.blocks,
                title: page.translated ? page.article.translatedTitle ?? summary.title : summary.title,
                feed: summary.feedTitle, author: summary.author, publishedAt: summary.publishedAt,
                typography: ArticleTypography(page.preferences)
            )
            if document != next {
                let sameArticle = document?.id == next.id
                let anchor = sameArticle && document?.blocks == next.blocks && view.readingOffset > 0
                    ? text.visibleCharacter : nil
                var fraction = page.preferences.rememberReadingPosition ? page.article.readingProgress : 0
                if sameArticle { fraction = scrollFraction(view) ?? 0 }
                if !sameArticle { imageCache.removeAll() }
                document = next
                clearViewportWork()
                images.removeAll(keepingCapacity: true)
                imageOffsets.removeAll(keepingCapacity: true)
                unavailableImages.removeAll()
                lastMatch = nil
                lastProgress = nil
                view.readerWidth = next.typography.width
                view.updateInsets()
                let contents = render(next)
                restoring = true
                needsRestore = true
                text.textStorage?.setAttributedString(contents)
                text.setSelectedRange(NSRange(location: 0, length: 0))
                restoring = false
                restoreTask = Task { [weak self, weak view, weak text] in
                    guard !Task.isCancelled, let self, let view, let text, self.document == next, self.needsRestore else { return }
                    self.restoreTask = nil
                    self.restoring = true
                    if let anchor, anchor < contents.length {
                        text.reveal(NSRange(location: anchor, length: 0), atTop: true)
                    } else {
                        view.layoutSubtreeIfNeeded()
                        view.scroll(toReadingOffset: view.readingExtent * min(max(fraction, 0), 1))
                    }
                    self.restoring = false
                    self.needsRestore = false
                    if text.selectedRange().length == 0 { self.parent.quote("") }
                    self.loadVisibleImages(text)
                }
            }

            if page.findRequest != findRequest {
                findRequest = page.findRequest
                let request = page.findRequest
                Task { [weak self, weak text] in
                    guard let self, let text, self.findRequest == request else { return }
                    self.find(in: text, query: self.parent.findQuery, backwards: self.parent.findBackwards)
                }
            }
        }

        private func render(_ document: Document) -> NSAttributedString {
            let text = NSMutableAttributedString()
            let style = document.typography
            var metadata = [document.feed]
            if let author = document.author, !author.isEmpty { metadata.append(author) }
            if let raw = document.publishedAt, let date = try? Date.ISO8601FormatStyle().parse(raw) {
                metadata.append(date.formatted(date: .abbreviated, time: .omitted))
            }
            style.title(document.title, metadata: metadata.joined(separator: " · "), into: text)
            var styles: [ArticleTypography.Style: [NSAttributedString.Key: Any]] = [:]
            func attributes(for key: ArticleTypography.Style) -> [NSAttributedString.Key: Any] {
                if let cached = styles[key] { return cached }
                let result = style.attributes(for: key)
                styles[key] = result
                return result
            }
            for block in document.blocks {
                let paragraph = attributes(for: .init(block))
                switch block.kind {
                case .image:
                    if let url = webURL(block.image) {
                        let attachment = ArticleImageAttachment(url: url)
                        let offset = text.length
                        attachment.image = imageCache[url] ?? NSImage(systemSymbolName: "photo", accessibilityDescription: block.alt)
                        let slot = ImageSlot(offset: offset, attachment: attachment)
                        images.append(slot)
                        imageOffsets[url, default: []].append(slot)
                        text.append(NSAttributedString(attachment: attachment, attributes: paragraph))
                    }
                case .rule:
                    text.append(NSAttributedString(string: "────────", attributes: paragraph))
                default:
                    for run in block.runs ?? [] {
                        var inline = attributes(for: .init(block, inline: run.style ?? 0))
                        if let link = webURL(run.link) { inline[.link] = link }
                        text.append(NSAttributedString(string: run.text, attributes: inline))
                    }
                }
                text.append(NSAttributedString(string: "\n", attributes: paragraph))
            }
            return text
        }

        fileprivate func observe(_ view: NSScrollView) {
            view.contentView.postsBoundsChangedNotifications = true
            NotificationCenter.default.addObserver(
                self, selector: #selector(viewportChanged(_:)),
                name: NSView.boundsDidChangeNotification, object: view.contentView
            )
        }

        fileprivate func stopObserving() {
            NotificationCenter.default.removeObserver(self)
            clearViewportWork()
        }

        private func clearViewportWork() {
            restoreTask?.cancel()
            restoreTask = nil
            viewportTask?.cancel()
            viewportTask = nil
            for task in imageTasks.values { task.cancel() }
            imageTasks.removeAll()
        }

        @objc private func viewportChanged(_ notification: Notification) {
            guard !restoring, !needsRestore, let clip = notification.object as? NSClipView,
                  let view = clip.enclosingScrollView as? ArticleScrollView,
                  let text = view.documentView as? ArticleTextView else { return }
            if let fraction = scrollFraction(view), fraction != lastProgress {
                lastProgress = fraction
                parent.progress(fraction)
            }
            guard !images.isEmpty, viewportTask == nil else { return }
            viewportTask = Task { [weak self, weak text] in
                do { try await Task.sleep(for: .milliseconds(60)) } catch { return }
                guard let self, let text else { return }
                self.viewportTask = nil
                self.loadVisibleImages(text)
            }
        }

        private func scrollFraction(_ view: ArticleScrollView) -> Double? {
            let extent = view.readingExtent
            guard extent > 0 else { return nil }
            return min(max(view.readingOffset / extent, 0), 1)
        }

        private func loadVisibleImages(_ text: ArticleTextView) {
            guard !images.isEmpty, let layout = text.textLayoutManager,
                  let visible = layout.textViewportLayoutController.viewportRange else { return }
            let documentStart = layout.documentRange.location
            let start = layout.offset(from: documentStart, to: visible.location)
            let end = layout.offset(from: documentStart, to: visible.endLocation)
            var low = 0
            var high = images.count
            while low < high {
                let middle = low + (high - low) / 2
                if images[middle].offset < start { low = middle + 1 } else { high = middle }
            }
            let near = images.dropFirst(low).prefix { $0.offset <= end }
            for slot in near {
                let url = slot.attachment.url
                guard imageTasks.count < 4 else { break }
                guard imageCache[url] == nil, imageTasks[url] == nil, !unavailableImages.contains(url) else { continue }
                var arguments: [String: any Encodable & Sendable] = ["url": url.absoluteString]
                if let referer = parent.article.link { arguments["referer"] = referer.absoluteString }
                imageTasks[url] = Task { [weak self, weak text, arguments] in
                    let response: ArticleImage? = try? await Backend.call("image", arguments)
                    let image = await Self.thumbnail(response?.bytes)
                    guard !Task.isCancelled, let self, let text else { return }
                    self.imageTasks[url] = nil
                    if let image {
                        let native = NSImage(cgImage: image, size: .zero)
                        self.imageCache[url] = native
                        text.textStorage?.beginEditing()
                        for candidate in self.imageOffsets[url] ?? [] {
                            candidate.attachment.image = native
                            text.textStorage?.edited(.editedAttributes, range: NSRange(location: candidate.offset, length: 1), changeInLength: 0)
                        }
                        text.textStorage?.endEditing()
                    } else {
                        self.unavailableImages.insert(url)
                    }
                    self.loadVisibleImages(text)
                }
            }
        }

        nonisolated private static func thumbnail(_ data: Data?) async -> CGImage? {
            await Task.detached(priority: .utility) {
                guard let data, let source = CGImageSourceCreateWithData(data as CFData, nil) else { return nil }
                let options: [CFString: Any] = [
                    kCGImageSourceCreateThumbnailFromImageAlways: true,
                    kCGImageSourceCreateThumbnailWithTransform: true,
                    kCGImageSourceThumbnailMaxPixelSize: 1800,
                ]
                return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
            }.value
        }

        private func find(in text: ArticleTextView, query: String, backwards: Bool) {
            guard !query.isEmpty else {
                lastMatch = nil
                lastQuery = ""
                return
            }
            let string = text.string as NSString
            let previous = query == lastQuery ? lastMatch : nil
            let edge = backwards ? previous?.location ?? string.length : previous.map(NSMaxRange) ?? 0
            let options: NSString.CompareOptions = backwards ? [.caseInsensitive, .backwards] : [.caseInsensitive]
            let range = backwards ? NSRange(location: 0, length: edge) : NSRange(location: edge, length: string.length - edge)
            var match = string.range(of: query, options: options, range: range)
            if match.location == NSNotFound { match = string.range(of: query, options: options) }
            lastQuery = query
            guard match.location != NSNotFound else {
                lastMatch = nil
                text.setSelectedRange(NSRange(location: min(text.selectedRange().location, string.length), length: 0))
                return
            }
            lastMatch = match
            needsRestore = false
            text.setSelectedRange(match)
            text.reveal(match)
        }

        func textViewDidChangeSelection(_ notification: Notification) {
            guard !restoring, let text = notification.object as? NSTextView else { return }
            let range = text.selectedRange()
            let selected = range.length > 0 ? (text.string as NSString).substring(with: range) : ""
            parent.quote(selected.trimmingCharacters(in: .whitespacesAndNewlines))
        }

        func textView(_ textView: NSTextView, clickedOnLink link: Any, at charIndex: Int) -> Bool {
            if let url = link as? URL, let address = webURL(url.absoluteString) { parent.openLink(address) }
            return true
        }
    }
}

private final class ArticleScrollView: NSScrollView {
    var readerWidth: CGFloat = 800

    // AppKit lets the article scroll behind the toolbar and insets its resting position.
    var readingOffset: CGFloat { contentView.bounds.minY + contentInsets.top }

    var readingExtent: CGFloat {
        let viewportHeight = contentView.bounds.height - contentInsets.top - contentInsets.bottom
        return max(0, (documentView?.frame.height ?? 0) - viewportHeight)
    }

    override func layout() {
        super.layout()
        updateInsets()
    }

    func updateInsets() {
        guard let text = documentView as? NSTextView else { return }
        var inset = ArticleTextView.minimumTextInset
        inset.width = max(inset.width, (contentSize.width - readerWidth) / 2)
        if text.textContainerInset != inset { text.textContainerInset = inset }
    }

    func scroll(toReadingOffset offset: CGFloat) {
        contentView.scroll(to: NSPoint(x: 0, y: offset - contentInsets.top))
        reflectScrolledClipView(contentView)
    }
}

private final class ArticleTextView: NSTextView {
    private static let topTextInset: CGFloat = 32
    private static let bottomTextInset: CGFloat = 46
    static let minimumTextInset = NSSize(width: 50, height: (topTextInset + bottomTextInset) / 2)

    var onImage: ((URL) -> Void)?

    override var textContainerOrigin: NSPoint {
        var origin = super.textContainerOrigin
        // NSTextView reserves the same inset on both sides when sizing the view.
        origin.y += Self.topTextInset - Self.minimumTextInset.height
        return origin
    }

    var visibleCharacter: Int? {
        guard let view = enclosingScrollView as? ArticleScrollView, let layout = textLayoutManager,
              layout.textViewportLayoutController.viewportRange != nil else { return nil }
        return characterIndexForInsertion(at: NSPoint(x: textContainerOrigin.x, y: view.readingOffset + 1))
    }

    func reveal(_ range: NSRange, atTop: Bool = false) {
        scrollRangeToVisible(range)
        guard atTop, let layout = textLayoutManager, let view = enclosingScrollView as? ArticleScrollView,
              let location = layout.location(layout.documentRange.location, offsetBy: range.location),
              let fragment = layout.textLayoutFragment(for: location) else { return }
        let line = fragment.textLineFragment(for: location, isUpstreamAffinity: false)
        let offset = fragment.layoutFragmentFrame.minY + (line?.typographicBounds.minY ?? 0) + textContainerOrigin.y
        view.scroll(toReadingOffset: offset)
    }

    override func mouseDown(with event: NSEvent) {
        if event.clickCount == 2, let storage = textStorage {
            let point = convert(event.locationInWindow, from: nil)
            let index = characterIndexForInsertion(at: point)
            for offset in [index, index - 1] where offset >= 0 && offset < storage.length {
                guard let attachment = storage.attribute(.attachment, at: offset, effectiveRange: nil) as? ArticleImageAttachment,
                      let layout = textLayoutManager,
                      let start = layout.location(layout.documentRange.location, offsetBy: offset),
                      let end = layout.location(start, offsetBy: 1),
                      let range = NSTextRange(location: start, end: end) else { continue }
                let local = CGPoint(x: point.x - textContainerOrigin.x, y: point.y - textContainerOrigin.y)
                var hit = false
                layout.enumerateTextSegments(in: range, type: .standard) { _, rect, _, _ in
                    hit = rect.contains(local)
                    return false
                }
                if hit {
                    onImage?(attachment.url)
                    return
                }
            }
        }
        super.mouseDown(with: event)
    }
}

private final class ArticleImageAttachment: NSTextAttachment {
    let url: URL

    init(url: URL) {
        self.url = url
        super.init(data: nil, ofType: nil)
    }

    required init?(coder: NSCoder) { nil }

    override func attachmentBounds(for attributes: [NSAttributedString.Key: Any], location: any NSTextLocation,
                                   textContainer: NSTextContainer?, proposedLineFragment: CGRect, position: CGPoint) -> CGRect {
        guard let size = image?.size, size.width > 0 else { return CGRect(x: 0, y: 0, width: 28, height: 22) }
        let scale = min(1, max(1, proposedLineFragment.width) / size.width)
        return CGRect(x: 0, y: 0, width: size.width * scale, height: size.height * scale)
    }
}
