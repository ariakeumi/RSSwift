import AppKit

enum ReadingPalette {
    static let sidebarTitle = adaptive(light: 0x444546, dark: 0xdfdfdf)
    static let sidebarMuted = adaptive(light: 0x77797b, dark: 0xababab)
    static let selectedSidebarMuted = adaptive(light: 0x696b6e, dark: 0xb8b8b8)
    static let sidebarSelection = adaptive(light: 0xd0d1d4, dark: 0x45474b)

    static let listBackground = adaptive(light: 0xf7f6f4, dark: 0x282828)
    static let listTitle = adaptive(light: 0x4a4949, dark: 0xdfdfdf)
    static let listMuted = adaptive(light: 0x949492, dark: 0x9b9b9b)
    static let selectedListMuted = adaptive(light: 0x747473, dark: 0xb0b0b0)
    static let listAccent = adaptive(light: 0x6f6f6e, dark: 0xb3b3b3)
    static let selectedRow = adaptive(light: 0xdedddb, dark: 0x3d3d3d)
    static let feedPlaceholderForeground = adaptive(light: 0x6f6f6e, dark: 0xb3b3b3)
    static let feedPlaceholderBackground = adaptive(light: 0xdedddb, dark: 0x454545)

    static let pageBackground = adaptive(light: 0xf9f8f5, dark: 0x2b2b29)
    static let title = adaptive(light: 0x4a4a49, dark: 0xdfdfdf)
    static let body = adaptive(light: 0x6f6f6e, dark: 0xbfbfbf)
    static let bodyMuted = adaptive(light: 0x727271, dark: 0xa0a0a0)
    static let link = adaptive(light: 0xb54234, dark: 0xf07868)
    static let codeBackground = adaptive(light: 0xeeebe5, dark: 0x383734)
    static let textSelection = adaptive(light: 0xe9d9cb, dark: 0x4b382f)

    private static func adaptive(light: UInt32, dark: UInt32) -> NSColor {
        NSColor(name: nil) { appearance in
            let hex = appearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua ? dark : light
            return NSColor(
                srgbRed: CGFloat((hex >> 16) & 0xff) / 255,
                green: CGFloat((hex >> 8) & 0xff) / 255,
                blue: CGFloat(hex & 0xff) / 255,
                alpha: 1
            )
        }
    }
}
