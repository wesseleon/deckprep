// The C functions Rust calls, and the one callback Swift uses to talk back.
// Every function here runs on the main thread.
import AppKit

public typealias DPCallback = @convention(c) (UnsafePointer<CChar>, UnsafePointer<CChar>) -> Void

private var callback: DPCallback?

/// Sends an event to Rust: a kind ("settings", "secret", "action", "toolbar", "import") and a JSON payload.
func send(_ kind: String, _ payload: Any) {
    guard let cb = callback,
          let data = try? JSONSerialization.data(withJSONObject: payload, options: [.fragmentsAllowed]),
          let json = String(data: data, encoding: .utf8) else { return }
    kind.withCString { k in json.withCString { j in cb(k, j) } }
}

func decode(_ json: UnsafePointer<CChar>) -> [String: Any] {
    let data = Data(String(cString: json).utf8)
    return (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] ?? [:]
}

@_cdecl("dp_set_callback")
public func dpSetCallback(_ cb: DPCallback) {
    callback = cb
}

@_cdecl("dp_free")
public func dpFree(_ p: UnsafeMutableRawPointer?) {
    free(p)
}

/// An SF Symbol as a black PNG, `points` tall at 3x, for use as a mask. Null if the symbol doesn't exist.
@_cdecl("dp_symbol_png")
public func dpSymbolPng(_ name: UnsafePointer<CChar>, _ points: Double, _ weight: Int32, _ outLen: UnsafeMutablePointer<Int>) -> UnsafeMutableRawPointer? {
    guard let data = Symbols.png(String(cString: name), points: points, weight: Int(weight)) else { return nil }
    let p = malloc(data.count)!
    data.copyBytes(to: p.assumingMemoryBound(to: UInt8.self), count: data.count)
    outLen.pointee = data.count
    return p
}

@_cdecl("dp_settings_show")
public func dpSettingsShow(_ json: UnsafePointer<CChar>, _ pane: UnsafePointer<CChar>) {
    // Build on a fresh turn of the main loop, not deep inside the web view's request handler.
    let v = decode(json), p = String(cString: pane)
    DispatchQueue.main.async { SettingsController.shared.show(v, pane: p) }
}

@_cdecl("dp_settings_update")
public func dpSettingsUpdate(_ json: UnsafePointer<CChar>) {
    let v = decode(json)
    DispatchQueue.main.async { SettingsController.shared.update(v) }
}

@_cdecl("dp_toolbar_install")
public func dpToolbarInstall(_ window: UnsafeMutableRawPointer) {
    let w = Unmanaged<NSWindow>.fromOpaque(window).takeUnretainedValue()
    MainToolbar.shared.install(on: w)
}

@_cdecl("dp_toolbar_update")
public func dpToolbarUpdate(_ json: UnsafePointer<CChar>) {
    let v = decode(json)
    DispatchQueue.main.async { MainToolbar.shared.update(v) }
}

@_cdecl("dp_tour_show")
public func dpTourShow(_ json: UnsafePointer<CChar>) {
    let v = decode(json)
    DispatchQueue.main.async { TourController.shared.show(v) }
}

@_cdecl("dp_inspector_update")
public func dpInspectorUpdate(_ json: UnsafePointer<CChar>) {
    let data = Data(String(cString: json).utf8)
    DispatchQueue.main.async { InspectorController.shared.update(data) }
}

@_cdecl("dp_import_update")
public func dpImportUpdate(_ json: UnsafePointer<CChar>) {
    let data = Data(String(cString: json).utf8)
    DispatchQueue.main.async { ImportController.shared.update(data) }
}

@_cdecl("dp_apply_update")
public func dpApplyUpdate(_ json: UnsafePointer<CChar>) {
    let data = Data(String(cString: json).utf8)
    DispatchQueue.main.async { ApplyController.shared.update(data) }
}

@_cdecl("dp_about_show")
public func dpAboutShow(_ json: UnsafePointer<CChar>) {
    let v = decode(json)
    DispatchQueue.main.async { AboutPanel.show(v) }
}

/// The app's accent colour for AppKit and SwiftUI, as macOS does for an app with its own:
/// the app's AppleAccentColor default (absent = follow the Mac).
@_cdecl("dp_set_accent")
public func dpSetAccent(_ name: UnsafePointer<CChar>) {
    // macOS keeps only its own eight accents per app. Deckprep's lime is the nearest of them
    // (green) for AppKit controls, and the real lime as the tint of Deckprep's SwiftUI views.
    let codes: [String: Int] = ["graphite": -1, "red": 0, "orange": 1, "yellow": 2, "green": 3, "deckprep": 3, "blue": 4, "purple": 5, "pink": 6]
    let id = String(cString: name)
    let code = codes[id]
    DispatchQueue.main.async {
        AppAccent.shared.tint = id == "deckprep" ? AppAccent.brand : nil
        let d = UserDefaults.standard
        let now = d.object(forKey: "AppleAccentColor") as? Int
        guard now != code || (code == nil && d.object(forKey: "AppleAccentColor") != nil) else { return }
        if let code { d.set(code, forKey: "AppleAccentColor") } else { d.removeObject(forKey: "AppleAccentColor") }
        // AppKit rereads the accent on this notification and redraws controls in the new colour.
        DistributedNotificationCenter.default().postNotificationName(.init("AppleColorPreferencesChangedNotification"), object: nil, userInfo: nil, deliverImmediately: true)
    }
}

import SwiftUI

/// The tint for Deckprep's SwiftUI views: nil follows the accent AppKit uses.
final class AppAccent: ObservableObject {
    static let shared = AppAccent()
    /// Deckprep's lime (--brand-strong in tokens.css).
    static let brand = Color(red: 0xa9 / 255, green: 0xd1 / 255, blue: 0x1c / 255)
    @Published var tint: Color?
}

/// Applies the app's tint to a view tree.
struct AccentTinted<V: View>: View {
    @ObservedObject var accent = AppAccent.shared
    let content: V
    var body: some View {
        if let t = accent.tint { content.tint(t) } else { content }
    }
}
