// swift-tools-version:5.9
// Native macOS parts of Deckprep: SF Symbols, the Settings window and the toolbar.
import PackageDescription

let package = Package(
    name: "DeckprepNative",
    platforms: [.macOS(.v13)],
    products: [.library(name: "DeckprepNative", type: .static, targets: ["DeckprepNative"])],
    targets: [
        .target(name: "DeckprepNative", path: "Sources/DeckprepNative"),
        // `swift run PaneProbe <pane>` lays out one Settings pane, to check it outside the app.
        .executableTarget(name: "PaneProbe", dependencies: ["DeckprepNative"], path: "Probe"),
    ]
)
