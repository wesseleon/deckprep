// Renders SF Symbols for the web view, which shows them as masks in currentColor.
import AppKit

enum Symbols {
    static func png(_ name: String, points: Double, weight: Int) -> Data? {
        let weights: [NSFont.Weight] = [.ultraLight, .thin, .light, .regular, .medium, .semibold, .bold, .heavy, .black]
        let w = weights[max(0, min(weights.count - 1, weight))]
        let scale = 3.0
        let config = NSImage.SymbolConfiguration(pointSize: points * scale, weight: w)
        guard let base = NSImage(systemSymbolName: name, accessibilityDescription: nil),
              let image = base.withSymbolConfiguration(config) else { return nil }
        // A square canvas so every symbol shares one box and baseline, as in a toolbar.
        let side = ceil(max(image.size.width, image.size.height, points * scale * 1.25))
        let size = NSSize(width: side, height: side)
        guard let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(side), pixelsHigh: Int(side), bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0) else { return nil }
        rep.size = size
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
        let r = NSRect(x: (side - image.size.width) / 2, y: (side - image.size.height) / 2, width: image.size.width, height: image.size.height)
        image.draw(in: r)
        NSColor.black.set()
        r.fill(using: .sourceAtop)
        NSGraphicsContext.restoreGraphicsState()
        return rep.representation(using: .png, properties: [:])
    }
}
