import AppKit
import DeckprepNative

setvbuf(stdout, nil, _IONBF, 0)
let app = NSApplication.shared
let id = CommandLine.arguments.dropFirst().first ?? "general"
if id == "quality" {
    app.setActivationPolicy(.regular)
    let n = MainActor.assumeIsolated { probeQuality() }
    print("WINDOW \(n)")
    DispatchQueue.main.asyncAfter(deadline: .now() + 6) { exit(0) }
    app.run()
} else if id.hasPrefix("apply") {
    // The Apply sheet: apply, apply-running or apply-done; its window number, for screencapture -l.
    app.setActivationPolicy(.regular)
    let n = MainActor.assumeIsolated { probeApply(String(id.dropFirst(6))) }
    print("WINDOW \(n)")
    DispatchQueue.main.asyncAfter(deadline: .now() + 8) { exit(0) }
    app.run()
} else if id == "about" {
    // The About panel, as the menu opens it.
    app.setActivationPolicy(.regular)
    "{\"name\":\"Deckprep\",\"version\":\"0.1.0\",\"author\":\"LEEEON\",\"url\":\"https://www.leeeon.studio\",\"legal\":\"MIT\"}".withCString { dpAboutShow($0) }
    DispatchQueue.main.asyncAfter(deadline: .now() + 2) {
        print("WINDOWS", NSApp.windows.map { "\(type(of: $0)) \($0.isVisible)" })
        exit(0)
    }
    app.run()
} else if id.hasPrefix("tour") {
    app.setActivationPolicy(.regular)
    let n = MainActor.assumeIsolated { probeTour(Int(id.dropFirst(4)) ?? 0) }
    print("WINDOW \(n)")
    app.activate(ignoringOtherApps: true)
    DispatchQueue.main.asyncAfter(deadline: .now() + 20) { exit(0) }
    app.run()
} else {
    print("PANE \(id) start")
    MainActor.assumeIsolated { print("PANE \(id) ok", probePane(id)) }
}
