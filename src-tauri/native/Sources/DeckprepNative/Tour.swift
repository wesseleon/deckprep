// The first-run tour on macOS: a sheet on the main window, built from Apple's own controls.
// It shares the Settings model, so whatever is changed here shows in Settings and back.
import AppKit
import SwiftUI

final class TourController {
    static let shared = TourController()
    private var sheet: NSWindow?

    func show(_ v: [String: Any]) {
        let m = SettingsController.shared.model
        m.load(v)
        guard sheet == nil, let main = MainToolbar.shared.window else { return }
        let host = NSHostingController(rootView: TourView(m: m) { [weak self] in self?.close() })
        let w = NSWindow(contentViewController: host)
        w.styleMask = [.titled, .fullSizeContentView]
        sheet = w
        main.beginSheet(w)
    }

    private func close() {
        guard let w = sheet else { return }
        w.sheetParent?.endSheet(w)
        sheet = nil
        send("action", ["id": "tourDone"])
    }
}

private extension View {
    /// Liquid Glass buttons on macOS 26 and later; the bordered styles before.
    /// Every button inside (Connect…, Test, pop-ups' neighbours) as a glass capsule.
    @ViewBuilder func glassControls() -> some View {
        if #available(macOS 26, *) {
            buttonStyle(.glass).buttonBorderShape(.capsule)
        } else {
            self
        }
    }

    @ViewBuilder func glassButton(prominent: Bool = false) -> some View {
        if #available(macOS 26, *) {
            if prominent { buttonStyle(.glassProminent).buttonBorderShape(.capsule) } else { buttonStyle(.glass).buttonBorderShape(.capsule) }
        } else {
            if prominent { buttonStyle(.borderedProminent) } else { buttonStyle(.bordered) }
        }
    }
}

final class TourStep: ObservableObject { @Published var value = 0 }

struct TourView: View {
    @ObservedObject var m: SettingsModel
    let done: () -> Void
    @StateObject private var at: TourStep
    private var step: Int { at.value }
    @StateObject private var connecting = Connecting()
    private let last = 4

    init(m: SettingsModel, start: Int = 0, done: @escaping () -> Void) {
        self.m = m
        self.done = done
        let t = TourStep()
        t.value = start
        _at = StateObject(wrappedValue: t)
    }

    var body: some View {
        VStack(spacing: 0) {
            Group {
                switch step {
                case 0: welcome
                case 1: features
                case 2: services
                case 3: ai
                default: ready
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            .glassControls()
            .id(step)
            // A short shift and fade, as in Apple's setup sheets; a full slide drags the forms.
            .transition(.asymmetric(insertion: .opacity.combined(with: .offset(x: 28)),
                                    removal: .opacity.combined(with: .offset(x: -28))))
            footer
        }
        .frame(width: 660, height: 660)
        .sheet(isPresented: Binding(get: { connecting.service != nil }, set: { if !$0 { connecting.service = nil } })) {
            if let s = connecting.service { ConnectSheet(service: s, m: m) { connecting.service = nil } }
        }
    }

    private func go(_ d: Int) {
        withAnimation(.smooth(duration: 0.3)) { at.value += d }
    }

    // MARK: Steps

    private var welcome: some View {
        VStack(spacing: 0) {
            Image(nsImage: NSApp.applicationIconImage)
                .resizable()
                .frame(width: 104, height: 104)
                .padding(.top, 40)
            Text("Welcome to Deckprep")
                .font(.largeTitle.weight(.bold))
                .padding(.top, 14)
            Text("Get tracks ready for the CDJs in a few clicks.")
                .font(.title3)
                .foregroundStyle(.secondary)
                .padding(.top, 4)
            VStack(alignment: .leading, spacing: 24) {
                feature("tag", "Tags and covers", "Finds the right title, artist, album and cover for every track, and writes them into the file.")
                feature("metronome", "Tempo and key", "Measures BPM and key on this Mac, in Camelot or musical notation.")
                feature("music.note.list", "Playlists", "Brings in playlists from Spotify, SoundCloud and Deezer, matched to the music you have.")
                feature("externaldrive", "Ready for the CDJs", "Writes the library Pioneer players read, with a backup first. No rekordbox needed.")
            }
            .padding(.top, 36)
            .padding(.horizontal, 72)
        }
    }

    private func feature(_ symbol: String, _ title: String, _ text: String) -> some View {
        HStack(alignment: .top, spacing: 18) {
            Image(systemName: symbol)
                .font(.system(size: 28, weight: .regular))
                .foregroundStyle(.tint)
                .frame(width: 40)
            VStack(alignment: .leading, spacing: 3) {
                Text(title).font(.headline)
                Text(text).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    private func header(_ title: String, _ text: String) -> some View {
        VStack(spacing: 6) {
            Text(title).font(.title.weight(.bold))
            Text(text).foregroundStyle(.secondary).multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
        }
        .padding(.top, 36)
        .padding(.horizontal, 56)
    }

    private var features: some View {
        VStack(spacing: 0) {
            header("Choose What You Use", "Turn on what fits how you play. Tempo, key and the Pioneer library are always there.")
            Form {
                Section {
                    featureToggle("writeTags", "tag", "Write tags into files", "Title, artist, BPM, key and covers go into the files, so every app and player sees them.")
                    featureToggle("rename", "pencil", "Rename files after their tags", "“01_track_final.mp3” becomes “Artist - Title.mp3”. Files without a title keep their name.")
                    featureToggle("engineLibrary", "externaldrive", "Also for Denon and Numark players", "Writes an Engine DJ library next to rekordbox’s, for the SC6000, Prime 4 and others.")
                    featureToggle("planner", "calendar", "Sets, gigs and smart crates", "Plan a night in chapters, see mix points between tracks and build crates from rules.")
                } footer: {
                    hint("All of these are in Settings too.")
                }
            }
            .formStyle(.grouped)
            .scrollContentBackground(.hidden)
            .frame(width: 600)
        }
    }

    private func featureToggle(_ key: String, _ symbol: String, _ title: String, _ text: String) -> some View {
        Toggle(isOn: m.bool(key)) {
            Label {
                Text(title)
                hint(text)
            } icon: {
                Image(systemName: symbol).foregroundStyle(.tint)
            }
        }
    }

    private var services: some View {
        VStack(spacing: 0) {
            header("Connect Your Services", "Deckprep looks up missing details and brings in playlists. Deezer and Apple Music work right away; the others need an app of your own.")
            Form {
                Section {
                    Toggle(isOn: m.bool("online")) {
                        Text("Look up details online")
                        hint("Sends artist and title, never audio. Tempo and key are always worked out on this Mac.")
                    }
                }
                Section {
                    ForEach(shownServices(soundcloudSignIn: m.soundcloudSignIn).filter(\.available), id: \.id) { ServiceRow(service: $0, m: m, connecting: connecting) }
                }
                .disabled(!((m.s["online"] as? Bool) ?? false))
                Section {
                    TextField(text: m.str("soundcloudProfile"), prompt: Text("soundcloud.com/yourname")) {
                        Text("Your SoundCloud profile")
                        hint("Optional. Your sets become playlists, and matching files take their covers.")
                    }
                }
                .disabled(!((m.s["online"] as? Bool) ?? false))
            }
            .formStyle(.grouped)
            .scrollContentBackground(.hidden)
            .frame(width: 600)
        }
    }

    private var ai: some View {
        VStack(spacing: 0) {
            header("Choose an AI for Fix Names", "Optional. Fix Names cleans up messy file names like “01_artist-title_FINAL(1)”. You can set it up later in Settings.")
            ProviderTiles(m: m, ids: ["apple", "claude", "openai", "gemini", "mistral", "ollama", "lmstudio", "omlx"])
                .padding(.horizontal, 50)
                .padding(.top, 24)
            AIPane(m: m, tiles: true)
        }
    }

    private var aiProvider: AIProvider? {
        aiProviders.first { $0.id == (m.s["aiProvider"] as? String) }
    }

    private var aiReady: Bool {
        guard let p = aiProvider else { return false }
        if p.id == "apple" { return appleAIStatus().isEmpty }
        return p.secret.map { m.has($0) } ?? true
    }

    private var ready: some View {
        let online = (m.s["online"] as? Bool) ?? false
        let spotify = m.has("spotifyClientSecret") && !((m.s["spotifyClientId"] as? String) ?? "").isEmpty
        return VStack(spacing: 0) {
            Image(systemName: "checkmark.circle.fill")
                .font(.system(size: 64))
                .symbolRenderingMode(.palette)
                .foregroundStyle(.white, .green)
                .padding(.top, 56)
            Text("You’re Ready")
                .font(.largeTitle.weight(.bold))
                .padding(.top, 14)
            Text("Plug in a USB stick or open a folder of music to start.")
                .font(.title3)
                .foregroundStyle(.secondary)
                .padding(.top, 4)
            Form {
                Section {
                    LabeledContent("Online lookups", value: online ? "Deezer and Apple Music" : "Off")
                    LabeledContent("On the stick", value: ["Pioneer library",
                                                          (m.s["engineLibrary"] as? Bool) == true ? "Engine DJ library" : nil,
                                                          (m.s["writeTags"] as? Bool) == true ? "tags in the files" : nil,
                                                          (m.s["rename"] as? Bool) == true ? "files renamed" : nil].compactMap { $0 }.joined(separator: ", "))
                    LabeledContent("Playlists", value: ["Deezer", spotify ? "Spotify" : "Spotify (up to 100 tracks)", "SoundCloud"].joined(separator: ", "))
                    LabeledContent("Fix Names", value: aiReady ? (aiProvider?.name ?? "") : "Not set up")
                } footer: {
                    hint("You can change all of this in Settings (⌘,).")
                }
            }
            .formStyle(.grouped)
            .scrollContentBackground(.hidden)
            .scrollDisabled(true)
            .frame(width: 600)
            .padding(.top, 20)
        }
    }

    // MARK: Footer

    private var footer: some View {
        HStack(spacing: 10) {
            HStack(spacing: 6) {
                ForEach(0...last, id: \.self) { i in
                    Capsule()
                        .fill(i == step ? Color.primary.opacity(0.8) : Color.secondary.opacity(0.35))
                        .frame(width: i == step ? 16 : 6, height: 6)
                }
            }
            .accessibilityElement()
            .accessibilityLabel("Step \(step + 1) of \(last + 1)")
            Spacer()
            if step == 0 {
                Button("Skip", action: done).glassButton()
            } else {
                Button("Back") { go(-1) }.glassButton()
            }
            Button(step == last ? "Get Started" : "Continue") { step == last ? done() : go(1) }
                .glassButton(prominent: true)
                // Return still continues, without AppKit's square default-button look.
                .keyboardShortcut(.return, modifiers: [])
        }
        .controlSize(.large)
        .padding(.horizontal, 24)
        .padding(.bottom, 22)
        .padding(.top, 12)
    }
}

/// For the probe: shows one step of the tour in a window, to look at.
public func probeTour(_ step: Int) -> Int {
    let m = SettingsController.shared.model
    m.load(["settings": ["online": true, "aiProvider": "apple"], "secrets": [String]()])
    let host = NSHostingController(rootView: TourView(m: m, start: step) {})
    let w = NSWindow(contentViewController: host)
    w.styleMask = [.titled, .fullSizeContentView]
    w.titlebarAppearsTransparent = true
    w.titleVisibility = .hidden
    w.center()
    w.makeKeyAndOrderFront(nil)
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { w.makeKey() }
    return w.windowNumber
}
