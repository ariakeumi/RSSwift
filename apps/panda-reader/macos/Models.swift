import Foundation

enum LibrarySource: String, Codable, CaseIterable, Sendable {
    case local, miniflux
    case freshRSS = "fresh_rss"

    var title: String {
        switch self {
        case .local: "Local subscriptions"
        case .miniflux: "Miniflux"
        case .freshRSS: "FreshRSS"
        }
    }
}

enum Scope: Hashable, Encodable, Sendable {
    case all, unread, starred, later, feed(Int64), folder(String)

    func encode(to encoder: any Encoder) throws {
        try filtered(unreadOnly: false).encode(to: encoder)
    }

    func filtered(unreadOnly: Bool) -> FilteredScope {
        switch self {
        case .all: FilteredScope(kind: "all")
        case .unread: FilteredScope(kind: "unread")
        case .starred: FilteredScope(kind: "starred")
        case .later: FilteredScope(kind: "later")
        case .feed(let id): FilteredScope(kind: unreadOnly ? "unread_feed" : "feed", id: id)
        case .folder(let name): FilteredScope(kind: unreadOnly ? "unread_folder" : "folder", folder: name)
        }
    }

    var isSubscription: Bool {
        switch self {
        case .feed, .folder: true
        default: false
        }
    }

    var icon: String {
        switch self {
        case .all: "tray.full"
        case .unread: "circle.inset.filled"
        case .starred: "star.fill"
        case .later: "bookmark"
        case .feed: "dot.radiowaves.up.forward"
        case .folder: "folder"
        }
    }
}

struct FilteredScope: Encodable, Sendable {
    var kind: String
    var id: Int64? = nil
    var folder: String? = nil

    func encode(to encoder: any Encoder) throws {
        enum Key: String, CodingKey { case kind, value }
        var container = encoder.container(keyedBy: Key.self)
        try container.encode(kind, forKey: .kind)
        if let id { try container.encode(id, forKey: .value) }
        if let folder { try container.encode(folder, forKey: .value) }
    }
}

struct Feed: Decodable, Identifiable, Sendable {
    struct IconSource: Hashable {
        let siteURL: String?
        let feedURL: String
    }

    let id: Int64
    let title: String
    let feedUrl: String
    let siteUrl: String?
    let folder: String?
    var unread: Int
    let lastError: String?
    let autoTranslateTitles: Bool
    let autoExtractFullText: Bool?
    let autoTranslate: Bool

    var iconSource: IconSource { IconSource(siteURL: siteUrl, feedURL: feedUrl) }
}

struct ArticleSummary: Decodable, Identifiable, Sendable {
    let id: Int64
    let feedId: Int64
    let feedTitle: String
    let title: String
    let url: String?
    let author: String?
    let snippet: String
    let publishedAt: String?
    var isRead: Bool
    var isStarred: Bool
    var readLater: Bool
    let feedAutoTranslateTitles: Bool
    let titleIsFuture: Bool
    let autoTranslatedTitle: String?
    let autoTranslatedTitleLang: String?

    var date: Date? {
        guard let publishedAt else { return nil }
        return try? Date.ISO8601FormatStyle().parse(publishedAt)
    }

    var link: URL? { webURL(url) }

    func displayTitle(language: String) -> String {
        autoTranslatedTitleLang == language ? autoTranslatedTitle ?? title : title
    }
}

struct ArticleCursor: Encodable, Sendable {
    let id: Int64
    let publishedAt: String?
}

struct Snapshot: Decodable, Sendable {
    let articles: [ArticleSummary]
    let feeds: [Feed]
    let hasMore: Bool
}

struct Article: Decodable, Sendable {
    var summary: ArticleSummary
    let url: String?
    let blocks: [ArticleBlock]
    let readingProgress: Double
    let revision: Int64
    let extracted: Bool
    let translated: Bool
    let translatedTitle: String?
    let translatedLang: String?
    var link: URL? { webURL(url) ?? summary.link }
}

struct ArticleBlock: Decodable, Equatable, Sendable {
    enum Kind: String, Decodable, Hashable, Sendable {
        case paragraph, heading, caption, code, table, rule, image
    }

    struct Run: Decodable, Equatable, Sendable {
        let text: String
        let link: String?
        let style: Int?
    }

    let kind: Kind
    let runs: [Run]?
    let image: String?
    let alt: String?
    let level: Int?
    let indent: Int?
    let quote: Int?
    let translated: Bool?
}

enum Mark: String, Sendable {
    case read, starred, later

    func value(in article: ArticleSummary) -> Bool {
        switch self {
        case .read: article.isRead
        case .starred: article.isStarred
        case .later: article.readLater
        }
    }

    func set(_ value: Bool, in article: inout ArticleSummary) {
        switch self {
        case .read: article.isRead = value
        case .starred: article.isStarred = value
        case .later: article.readLater = value
        }
    }
}

struct Preferences: Decodable, Sendable {
    var librarySource: LibrarySource = .local
    var lastRefreshAt: String?
    var theme = "reeder"
    var sidebarCollapsed = false
    var uiFontSize = 18.0
    var articleListFontFamily = ""
    var articleListFontSize = 15.0
    var readerFontFamily = "sans"
    var readerFontSize = 19.0
    var readerTitleFontSize: Double?
    var readerLineHeight = 1.65
    var readerContentWidth = 800.0
    var readerParagraphSpacing = 1.35
    var markReadOnOpen = true
    var rememberReadingPosition = true
    var language = "english"
    var translationLanguage = "zh_cn"
    var paragraphIndent = false
    var autoTranslateTitles = false
    var onlyTranslateFutureTitles = true
    var autoExtractFullText = true
    var contentExtractor = "dom_smoothie"
    var hideImages = false
    var collapsedFolders: [String] = []
    var folderOrder: [String] = []
    var folderIcons: [String: String] = [:]
    var translationLayout = "immersive"
    var shareTemplate = "{title}\\n{url}"
    var checkForUpdates = true
    var detailedSyncLogging = false
    var syncLogRetentionDays = 30
    var articleNetworkMode = "system"
    var articleProxyUrl = ""
    var trustedProxyFakeIpRanges = ""
    var keyboardShortcuts: [String: String] = [:]
    var vimNavigation = false

    var translationCode: String {
        switch translationLanguage {
        case "zh_cn": "zh-Hans"
        case "zh_tw": "zh-Hant"
        case "french": "fr"
        case "german": "de"
        case "japanese": "ja"
        default: "en"
        }
    }
}

struct ProviderSettings: Decodable, Sendable {
    let endpoint: String
    let username: String
    let secret: String
}

struct Startup: Decodable, Sendable {
    let preferences: Preferences
    let providers: [String: ProviderSettings]
    let translator: [String: String]
    let directory: String
    let version: String
}

struct Plugin: Decodable, Identifiable, Sendable {
    struct Manifest: Decodable, Sendable {
        let id: String
        let name: String
        let version: String
        let description: String?
    }
    let manifest: Manifest
    let enabled: Bool
    let bundled: Bool
    let lastError: String?
    var id: String { manifest.id }
}

struct CommunityPlugin: Decodable, Identifiable, Sendable {
    let id: String
    let name: String
    let version: String
    let description: String?
}

struct TranslationUsage: Decodable, Sendable {
    let day: String
    let provider: String
    let requests: Int
    let characters: Int
    let inputTokens: Int
    let outputTokens: Int
}

struct UpdateInfo: Decodable, Sendable {
    let status: String
    let version: String?
    let message: String?
    let url: String?
}

struct RestoreResult: Decodable, Sendable {
    let restart: Bool
    let count: Int?
}

func webURL(_ raw: String?) -> URL? {
    guard let raw, let url = URL(string: raw),
          let scheme = url.scheme?.lowercased(), ["http", "https"].contains(scheme),
          url.host != nil else { return nil }
    return url
}
