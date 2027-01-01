// The About panel: AppKit's own, with the credit line carrying the LEEEON mark
// (the same one as on the welcome screen), which a plain-text copyright can't.
import AppKit

private let markPath = "M 41.867 12.132 L 43.043 13.309 C 43.123 13.388 43.123 13.517 43.043 13.597 L 31.177 25.463 C 29.387 27.253 26.485 27.253 24.694 25.463 L 23.729 24.497 C 23.649 24.417 23.649 24.288 23.729 24.209 L 24.905 23.032 L 26.082 21.856 C 26.161 21.776 26.29 21.776 26.37 21.856 L 27.335 22.822 C 27.667 23.153 28.204 23.153 28.536 22.822 L 40.402 10.956 C 40.481 10.876 40.61 10.876 40.69 10.956 Z M 23.831 3.078 C 26.08 0.83 29.602 0.482 32.247 2.245 C 35.749 4.58 36.24 9.534 33.264 12.51 L 20.348 25.426 C 18.538 27.236 15.602 27.236 13.792 25.426 L 1.958 13.592 C 1.879 13.513 1.879 13.384 1.958 13.304 L 4.311 10.951 C 4.391 10.871 4.52 10.871 4.599 10.951 L 16.433 22.785 C 16.785 23.137 17.355 23.137 17.707 22.785 L 30.622 9.869 C 31.932 8.56 31.716 6.38 30.175 5.353 C 29.011 4.577 27.462 4.73 26.473 5.719 L 23.823 8.369 C 23.094 9.098 21.912 9.098 21.182 8.369 L 18.533 5.719 C 17.544 4.73 15.994 4.577 14.83 5.353 C 13.29 6.38 13.074 8.56 14.383 9.869 L 21.268 16.754 C 21.347 16.833 21.347 16.962 21.268 17.042 L 20.091 18.218 L 18.915 19.395 C 18.835 19.474 18.706 19.474 18.626 19.395 L 11.742 12.51 C 8.766 9.534 9.257 4.58 12.759 2.245 C 15.404 0.482 18.926 0.83 21.174 3.078 L 22.359 4.263 C 22.438 4.343 22.567 4.343 22.647 4.263 Z"

/// The mark in a text colour: white in dark mode, black in light. (A text attachment
/// doesn't tint template images, so the image paints itself in the colour as it draws.)
func markImage(height: CGFloat, colour: NSColor = .labelColor) -> NSImage? {
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 45 28\"><path fill=\"#000\" d=\"\(markPath)\"/></svg>"
    guard let shape = NSImage(data: Data(svg.utf8)) else { return nil }
    let size = NSSize(width: height * 45 / 28, height: height)
    return NSImage(size: size, flipped: false) { rect in
        shape.draw(in: rect)
        colour.set()
        rect.fill(using: .sourceAtop)
        return true
    }
}

enum AboutPanel {
    static func show(_ v: [String: Any]) {
        let font = NSFont.systemFont(ofSize: NSFont.smallSystemFontSize)
        let para = NSMutableParagraphStyle()
        para.alignment = .center
        para.lineSpacing = 2
        let base: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: NSColor.secondaryLabelColor, .paragraphStyle: para]
        let credits = NSMutableAttributedString(string: "Made with love by ", attributes: base)
        let url = (v["url"] as? String).flatMap(URL.init(string:))
        // The mark, the space and the name are one link, and dim together on hover.
        let linkStart = credits.length
        var markAt: Int?
        if let img = markImage(height: font.capHeight * 1.25) {
            let att = NSTextAttachment()
            att.image = img
            // Sit the mark on the baseline, as the letters do.
            att.bounds = NSRect(x: 0, y: -1, width: img.size.width, height: img.size.height)
            let mark = NSMutableAttributedString(attachment: att)
            mark.addAttributes(base, range: NSRange(location: 0, length: mark.length))
            if let url { mark.addAttribute(.link, value: url, range: NSRange(location: 0, length: mark.length)) }
            markAt = credits.length
            credits.append(mark)
            var gap = base
            if let url { gap[.link] = url }
            credits.append(NSAttributedString(string: " ", attributes: gap))
        }
        var name = base
        name[.foregroundColor] = NSColor.labelColor
        if let url { name[.link] = url }
        credits.append(NSAttributedString(string: (v["author"] as? String) ?? "LEEEON", attributes: name))
        let nameRange = NSRange(location: linkStart, length: credits.length - linkStart)
        let markHeight = font.capHeight * 1.25
        // The copyright line comes from the bundle (tauri.conf.json), below the credits; "legal" adds
        // another line only when given.
        let legal = (v["legal"] as? String) ?? ""
        credits.append(NSAttributedString(string: " in Amsterdam" + (legal.isEmpty ? "" : "\n\(legal)"), attributes: base))

        var options: [NSApplication.AboutPanelOptionKey: Any] = [
            .applicationName: (v["name"] as? String) ?? "Deckprep",
            .credits: credits,
        ]
        if let version = v["version"] as? String {
            options[.applicationVersion] = version
            options[.version] = ""
        }
        // Given by a dev run; a built app's own icon is used otherwise.
        if let b64 = v["icon"] as? String, let data = Data(base64Encoded: b64), let icon = NSImage(data: data) {
            options[.applicationIcon] = icon
        } else {
            options[.applicationIcon] = NSApp.applicationIconImage
        }
        NSApp.activate(ignoringOtherApps: true)
        NSApp.orderFrontStandardAboutPanel(options: options)
        DispatchQueue.main.async { quietLink(nameRange, mark: markAt, markHeight: markHeight) }
    }

    /// Keeps the name a link (pointing hand, opens the site) without the blue and the
    /// underline, and dims it softly under the pointer.
    private static var hover: LinkHover?
    private static func quietLink(_ range: NSRange, mark: Int?, markHeight: CGFloat) {
        guard let tv = NSApp.windows.lazy.compactMap({ findText($0.contentView) }).first,
              let lm = tv.layoutManager, let tc = tv.textContainer else { return }
        tv.linkTextAttributes = [.cursor: NSCursor.pointingHand]
        let glyphs = lm.glyphRange(forCharacterRange: range, actualCharacterRange: nil)
        var rect = lm.boundingRect(forGlyphRange: glyphs, in: tc)
        rect.origin.x += tv.textContainerOrigin.x
        rect.origin.y += tv.textContainerOrigin.y
        if let old = hover { tv.trackingAreas.filter { $0.owner === old }.forEach(tv.removeTrackingArea) }
        let h = LinkHover(tv, range, mark: mark, markHeight: markHeight)
        hover = h
        tv.addTrackingArea(NSTrackingArea(rect: rect, options: [.mouseEnteredAndExited, .activeAlways], owner: h))
    }

    private static func findText(_ v: NSView?) -> NSTextView? {
        guard let v else { return nil }
        if let tv = v as? NSTextView, tv.string.hasPrefix("Made with love") { return tv }
        for sub in v.subviews { if let tv = findText(sub) { return tv } }
        return nil
    }
}

private final class LinkHover: NSResponder {
    weak var tv: NSTextView?
    let range: NSRange
    let mark: Int?, markHeight: CGFloat
    init(_ tv: NSTextView, _ range: NSRange, mark: Int?, markHeight: CGFloat) {
        self.tv = tv; self.range = range; self.mark = mark; self.markHeight = markHeight; super.init()
    }
    required init?(coder: NSCoder) { nil }
    override func mouseEntered(with event: NSEvent) { tint(.secondaryLabelColor) }
    override func mouseExited(with event: NSEvent) { tint(.labelColor) }
    private func tint(_ c: NSColor) {
        NSAnimationContext.runAnimationGroup { _ in
            guard let tv, let ts = tv.textStorage else { return }
            ts.addAttribute(.foregroundColor, value: c, range: range)
            // The mark is an image, so it gets redrawn in the same colour.
            if let at = mark, let att = ts.attribute(.attachment, at: at, effectiveRange: nil) as? NSTextAttachment {
                att.image = markImage(height: markHeight, colour: c)
                tv.layoutManager?.invalidateDisplay(forCharacterRange: NSRange(location: at, length: 1))
            }
        }
    }
}
