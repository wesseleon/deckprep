import AppKit
import DeckprepNative

setvbuf(stdout, nil, _IONBF, 0)
let app = NSApplication.shared
let id = CommandLine.arguments.dropFirst().first ?? "general"
if id.hasPrefix("tour") {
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
