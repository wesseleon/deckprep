import AppKit
import DeckprepNative

_ = NSApplication.shared
let id = CommandLine.arguments.dropFirst().first ?? "general"
print("PANE \(id) start")
MainActor.assumeIsolated { print("PANE \(id) ok", probePane(id)) }
