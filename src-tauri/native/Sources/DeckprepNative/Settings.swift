// The Settings window on macOS: a real NSTabViewController with toolbar tabs (SF Symbols)
// and SwiftUI grouped forms, so every tab, switch and pop-up is Apple's own control.
import AppKit
import SwiftUI

// MARK: - Model

final class SettingsModel: ObservableObject {
    @Published var s: [String: Any] = [:]
    @Published var secrets: Set<String> = []
    @Published var version = ""
    @Published var glassSupported = false
    @Published var soundcloudSignIn = false
    @Published var cacheSize: Int64 = -1

    func load(_ v: [String: Any]) {
        if let s = v["settings"] as? [String: Any] { self.s = s }
        if let sec = v["secrets"] as? [String] { secrets = Set(sec) }
        if let ver = v["version"] as? String { version = ver }
        if let g = v["glassSupported"] as? Bool { glassSupported = g }
        if let g = v["soundcloudSignIn"] as? Bool { soundcloudSignIn = g }
        if let c = v["cacheSize"] as? NSNumber { cacheSize = c.int64Value }
    }

    private func commit() { send("settings", s) }

    func bool(_ k: String) -> Binding<Bool> {
        Binding(get: { (self.s[k] as? Bool) ?? false }, set: { self.s[k] = $0; self.commit() })
    }
    func str(_ k: String) -> Binding<String> {
        Binding(get: { (self.s[k] as? String) ?? "" }, set: { self.s[k] = $0; self.commit() })
    }
    func num(_ k: String) -> Binding<Double> {
        Binding(get: { (self.s[k] as? NSNumber)?.doubleValue ?? 0 }, set: { self.s[k] = $0; self.commit() })
    }
    var output: [String: Any] { s["output"] as? [String: Any] ?? [:] }
    func setOutput(_ k: String, _ v: Any) {
        var o = output
        o[k] = v
        s["output"] = o
        commit()
    }
    func outStr(_ k: String) -> Binding<String> {
        Binding(get: { (self.output[k] as? String) ?? "" }, set: { self.setOutput(k, $0) })
    }
    /// A nullable number shown as a pop-up: "keep" stands for null.
    func outOptional(_ k: String) -> Binding<String> {
        Binding(get: { (self.output[k] as? NSNumber).map { "\($0.intValue)" } ?? "keep" },
                set: { self.setOutput(k, $0 == "keep" ? NSNull() : (Int($0) ?? 0) as Any) })
    }
    func has(_ secret: String) -> Bool { secrets.contains(secret) }

    /// Whether `item` is in the list setting `k`, as a checkbox. `order` keeps the list in a fixed order.
    func member(_ k: String, _ item: String, order: [String], fallback: [String] = []) -> Binding<Bool> {
        Binding(
            get: { ((self.s[k] as? [String]) ?? fallback).contains(item) },
            set: { on in
                let now = Set((self.s[k] as? [String]) ?? fallback)
                self.s[k] = order.filter { $0 == item ? on : now.contains($0) }
                self.commit()
            })
    }
}

// MARK: - Rows

final class TextBox: ObservableObject { @Published var value = "" }

struct Secret: View {
    let name: String
    let title: String
    var prompt = ""
    @ObservedObject var model: SettingsModel
    @StateObject private var box = TextBox()
    private var value: String { box.value }

    var body: some View {
        LabeledContent {
            HStack {
                SecureField(title, text: $box.value, prompt: Text(model.has(name) ? "Saved in your keychain" : (prompt.isEmpty ? "Paste your key" : prompt)))
                    .labelsHidden()
                    .textFieldStyle(.roundedBorder)
                    .frame(width: 240)
                    .onSubmit(save)
                if !value.isEmpty {
                    Button("Save", action: save)
                } else if model.has(name) {
                    Button("Remove") { send("secret", ["name": name, "value": ""]) }
                }
            }
        } label: {
            Text(title)
        }
    }

    private func save() {
        send("secret", ["name": name, "value": value.trimmingCharacters(in: .whitespacesAndNewlines)])
        box.value = ""
    }
}

func hint(_ text: String) -> some View {
    Text(text).font(.callout).foregroundStyle(.secondary)
}

private func pane<C: View>(@ViewBuilder _ content: () -> C) -> some View {
    CappedPane(content: content())
}

/// A pane as tall as its content up to a calm height; longer panes scroll.
/// The content is measured once more, hidden, at its full height.
private struct CappedPane<C: View>: View {
    let content: C
    static var cap: CGFloat { 520 }
    @StateObject private var h = PaneHeight()
    private func form(_ c: C) -> some View {
        Form { c }.formStyle(.grouped).scrollContentBackground(.hidden).frame(width: 600)
    }
    var body: some View {
        form(content)
            .frame(height: h.value.map { min($0, Self.cap) } ?? Self.cap)
            .background(
                form(content)
                    .fixedSize(horizontal: false, vertical: true)
                    .background(GeometryReader { g in Color.clear.preference(key: PaneHeightKey.self, value: g.size.height) })
                    .hidden()
                    .allowsHitTesting(false)
                    .accessibilityHidden(true),
                alignment: .top
            )
            .onPreferenceChange(PaneHeightKey.self) { v in if v > 0, v != h.value { h.value = v } }
    }
}

final class PaneHeight: ObservableObject { @Published var value: CGFloat? }

private struct PaneHeightKey: PreferenceKey {
    static var defaultValue: CGFloat { 0 }
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = max(value, nextValue()) }
}

/// A naming pattern with a menu of fields and a live example.
private struct PatternField: View {
    let title: String, key: String
    @ObservedObject var m: SettingsModel
    static let fields: [(String, String)] = [
        ("artist", "Artist"), ("title", "Title"), ("remixer", "Remixer"), ("album", "Album"), ("albumArtist", "Album Artist"),
        ("genre", "Genre"), ("label", "Label"), ("year", "Year"), ("track", "Track Number"), ("bpm", "BPM"), ("key", "Key"),
    ]
    static let example = ["artist": "Genex", "title": "Figura", "remixer": "", "album": "Figura EP", "albumArtist": "Genex",
                          "genre": "Techno", "label": "Ritmo", "year": "2026", "track": "01", "bpm": "144", "key": "6A"]

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                PatternTokens(pattern: m.str(key), names: Dictionary(uniqueKeysWithValues: Self.fields), label: title)
                    .frame(minWidth: 220, maxWidth: 320)
                Menu {
                    ForEach(Self.fields, id: \.0) { f in
                        Button(f.1) {
                            let v = m.str(key).wrappedValue
                            m.str(key).wrappedValue = v + (v.isEmpty || v.hasSuffix(" ") || v.hasSuffix("/") ? "" : " - ") + "{\(f.0)}"
                        }
                    }
                } label: { Image(systemName: "plus") }
                .menuStyle(.button)
                .fixedSize()
                .help("Add a field")
            }
            Text("For example: \(preview)").font(.callout).foregroundStyle(.secondary)
        }
    }

    private var preview: String {
        var out = (m.s[key] as? String) ?? ""
        for (k, v) in Self.example { out = out.replacingOccurrences(of: "{\(k)}", with: v) }
        return key == "filePattern" ? out + ".mp3" : out
    }
}

/// A naming pattern as Finder's Rename format shows it: each field a rounded token,
/// the text between them typed as it is.
private final class FieldToken: NSObject {
    let key: String
    init(_ key: String) { self.key = key }
}

private struct PatternTokens: NSViewRepresentable {
    @Binding var pattern: String
    let names: [String: String]
    let label: String

    static func parse(_ p: String) -> [Any] {
        var out: [Any] = []
        var rest = Substring(p)
        while let open = rest.firstIndex(of: "{"), let close = rest[open...].firstIndex(of: "}") {
            if open > rest.startIndex { out.append(String(rest[..<open])) }
            out.append(FieldToken(String(rest[rest.index(after: open)..<close])))
            rest = rest[rest.index(after: close)...]
        }
        if !rest.isEmpty { out.append(String(rest)) }
        return out
    }
    static func join(_ objects: [Any]) -> String {
        objects.map { ($0 as? FieldToken).map { "{\($0.key)}" } ?? "\($0)" }.joined()
    }

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeNSView(context: Context) -> NSTokenField {
        let f = NSTokenField()
        f.delegate = context.coordinator
        f.tokenStyle = .none
        // Nothing typed turns into a token: only fields from the menu are tokens.
        f.tokenizingCharacterSet = CharacterSet(charactersIn: "\u{1}")
        f.completionDelay = 0
        f.setAccessibilityLabel(label)
        f.objectValue = Self.parse(pattern)
        return f
    }

    func updateNSView(_ f: NSTokenField, context: Context) {
        context.coordinator.parent = self
        if f.currentEditor() == nil || Self.join(f.objectValue as? [Any] ?? []) != pattern,
           Self.join(f.objectValue as? [Any] ?? []) != pattern {
            f.objectValue = Self.parse(pattern)
        }
    }

    final class Coordinator: NSObject, NSTokenFieldDelegate {
        var parent: PatternTokens
        init(_ p: PatternTokens) { parent = p }

        func tokenField(_ tokenField: NSTokenField, styleForRepresentedObject representedObject: Any) -> NSTokenField.TokenStyle {
            representedObject is FieldToken ? .rounded : .none
        }
        func tokenField(_ tokenField: NSTokenField, displayStringForRepresentedObject representedObject: Any) -> String? {
            if let t = representedObject as? FieldToken { return parent.names[t.key] ?? t.key }
            return representedObject as? String
        }
        func tokenField(_ tokenField: NSTokenField, editingStringForRepresentedObject representedObject: Any) -> String? {
            if let t = representedObject as? FieldToken { return "{\(t.key)}" }
            return representedObject as? String
        }
        func tokenField(_ tokenField: NSTokenField, representedObjectForEditing editingString: String) -> Any? {
            let parts = PatternTokens.parse(editingString)
            return parts.count == 1 ? parts[0] : editingString
        }
        func controlTextDidChange(_ obj: Notification) { push(obj) }
        func controlTextDidEndEditing(_ obj: Notification) { push(obj) }
        private func push(_ obj: Notification) {
            guard let f = obj.object as? NSTokenField else { return }
            let v = PatternTokens.join(f.objectValue as? [Any] ?? [])
            if v != parent.pattern { parent.pattern = v }
        }
    }
}

// MARK: - Panes

private struct SavingSection: View {
    @ObservedObject var m: SettingsModel
    var body: some View {
        Section("Saving") {
            Picker(selection: Binding(
                get: { m.s["destination"] is String ? "folder" : "inplace" },
                set: { v in
                    if v == "inplace" { m.s["destination"] = NSNull(); send("settings", m.s) } else { GeneralPane.chooseFolder(m) }
                })) {
                Text("Open stick or folder").tag("inplace")
                Text("Another folder…").tag("folder")
            } label: {
                Text("Save changes to")
                hint((m.s["destination"] as? String) ?? "The stick or folder that’s open. Its library is backed up first.")
            }
            if m.s["destination"] is String {
                Picker("Folders", selection: m.str("layout")) {
                    Text("As they are").tag("keepFolders")
                    Text("Artist / Album").tag("artistAlbum")
                    Text("Custom").tag("custom")
                }
                if (m.s["layout"] as? String) == "custom" {
                    PatternField(title: "Folder pattern", key: "folderPattern", m: m)
                }
            }
            Toggle(isOn: m.bool("folderPlaylists")) {
                Text("Playlists from folders")
                hint("One playlist per top-level folder, to browse on the player.")
            }
            Toggle(isOn: m.bool("retireOneLibrary")) {
                Text("Set rekordbox’s newer library aside")
                hint("Newer players read exportLibrary.db first. Moving it into the backup makes them read this app’s library.")
            }
            Toggle(isOn: m.bool("engineLibrary")) {
                Text("Also for Denon and Numark players")
                hint("Writes an Engine DJ library next to rekordbox’s, for players such as the SC6000 and Prime 4. Made for Engine DJ 4; Denon doesn’t support libraries from other apps.")
            }
        }
    }
}

private struct NamingSection: View {
    @ObservedObject var m: SettingsModel
    var body: some View {
        Section {
            Toggle(isOn: m.bool("rename")) {
                Text("Rename files after their tags")
                hint("Files without a title keep their name.")
            }
            if (m.s["rename"] as? Bool) == true {
                PatternField(title: "File name", key: "filePattern", m: m)
            }
        } header: { Text("Naming") }
    }
}

private struct TagsSection: View {
    @ObservedObject var m: SettingsModel
    var body: some View {
        Section("Tags") {
            Toggle(isOn: m.bool("writeTags")) {
                Text("Write tags into files")
                hint("Title, artist, album, BPM, key and the rest, in the file itself.")
            }
            Toggle("Embed covers", isOn: m.bool("embedArtwork"))
            Picker("Key notation", selection: m.str("keyNotation")) {
                Text("Camelot (8A)").tag("camelot")
                Text("Musical (Am)").tag("musical")
            }
        }
    }
}

private struct AppearanceSection: View {
    @ObservedObject var m: SettingsModel
    var body: some View {
        Section("Appearance") {
            Toggle(isOn: m.bool("glass")) {
                Text("Liquid Glass")
                hint(m.glassSupported ? "Glass behind the sidebar and toolbar. Turn it off for a solid window." : "Needs macOS 26 or later.")
            }
            .disabled(!m.glassSupported)
            Picker("Theme", selection: m.str("theme")) {
                Text("System").tag("system")
                Text("Light").tag("light")
                Text("Dark").tag("dark")
            }
            LabeledContent("Accent color") { AccentDots(selection: m.str("accent")) }
        }
    }
}

struct GeneralPane: View {
    @ObservedObject var m: SettingsModel
    var body: some View {
        pane {
            SavingSection(m: m)
            NamingSection(m: m)
            TagsSection(m: m)
            AppearanceSection(m: m)
        }
    }

    static func chooseFolder(_ m: SettingsModel) {
        let p = NSOpenPanel()
        p.canChooseDirectories = true
        p.canChooseFiles = false
        p.canCreateDirectories = true
        p.prompt = "Choose"
        p.message = "Choose where to save"
        let done: (NSApplication.ModalResponse) -> Void = { r in
            if r == .OK, let url = p.url { m.s["destination"] = url.path; send("settings", m.s) }
            m.objectWillChange.send()
        }
        if let w = SettingsController.shared.window { p.beginSheetModal(for: w, completionHandler: done) } else { done(p.runModal()) }
    }
}

// The same lists as src/columns.ts.
let columnChoices: [(String, String)] = [
    ("album", "Album"), ("albumArtist", "Album Artist"), ("remixer", "Remixer"), ("genre", "Genre"), ("label", "Label"),
    ("year", "Year"), ("trackNumber", "Track Number"), ("bpm", "BPM"), ("key", "Key"), ("energy", "Energy"),
    ("lufs", "Loudness (LUFS)"), ("cues", "Hot Cues"), ("duration", "Time"), ("format", "Format"), ("bitrate", "Bit Rate"),
    ("sampleRate", "Sample Rate"), ("size", "Size"), ("comment", "Comment"), ("isrc", "ISRC"), ("folder", "Folder"), ("fileName", "File Name"),
]
let defaultColumns = ["album", "genre", "bpm", "key", "energy", "lufs", "duration", "format"]
let inspectorSections: [(String, String)] = [
    ("album", "Album"), ("sound", "Sound (genre, BPM, key)"), ("cues", "Hot Cues"), ("more", "More (label, comment, ISRC)"),
    ("matches", "Matches"), ("analysis", "Analysis"), ("loudness", "Loudness"), ("quality", "Quality"), ("file", "File"),
]

/// What Deckprep shows: features, the track list's columns and the inspector's sections.
struct DisplayPane: View {
    @ObservedObject var m: SettingsModel
    private let grid = [GridItem(.adaptive(minimum: 150), alignment: .leading)]

    var body: some View {
        pane {
            Section {
                Toggle(isOn: m.bool("planner")) {
                    Text("Sets, gigs and smart crates")
                    hint("Plan sets in chapters, see mix points and build crates from rules.")
                }
                Toggle(isOn: m.bool("engineLibrary")) {
                    Text("Also for Denon and Numark players")
                    hint("Writes an Engine DJ library next to rekordbox’s.")
                }
            } header: { Text("Features") } footer: {
                hint("Turned off, a feature leaves the sidebar and the menus. What it made stays, and comes back when you turn it on.")
            }
            Section {
                LazyVGrid(columns: grid, alignment: .leading, spacing: 8) {
                    ForEach(columnChoices, id: \.0) { c in
                        Toggle(c.1, isOn: m.member("columns", c.0, order: columnChoices.map(\.0), fallback: defaultColumns))
                            .toggleStyle(.checkbox)
                    }
                }
            } header: { Text("Columns") } footer: {
                hint("Right-click the list’s header to change them there too. Narrow windows drop some to keep titles readable.")
            }
            Section {
                LazyVGrid(columns: grid, alignment: .leading, spacing: 8) {
                    ForEach(inspectorSections, id: \.0) { c in
                        // Stored as the hidden ones, so new sections show by default.
                        let hidden = m.member("inspectorHidden", c.0, order: inspectorSections.map(\.0))
                        Toggle(c.1, isOn: Binding(get: { !hidden.wrappedValue }, set: { hidden.wrappedValue = !$0 }))
                            .toggleStyle(.checkbox)
                    }
                }
            } header: { Text("Track Details") } footer: {
                hint("The sections the inspector shows for a track. Title and artist always show.")
            }
        }
    }
}

struct FormatPane: View {
    @ObservedObject var m: SettingsModel
    static let hints = [
        "keep": "Every file stays in its own format.",
        "flac": "Lossless, about half the size of WAV. Needs a CDJ-2000NXS2, CDJ-3000, XDJ-1000MK2 or newer.",
        "wav": "Lossless and plays on every CDJ. Some players don’t show WAV tags.",
        "aiff": "Lossless, plays on every CDJ, and keeps tags and covers well.",
        "mp3": "Smallest files and plays everywhere, with some loss of quality.",
    ]
    var body: some View {
        let format = (m.output["format"] as? String) ?? "keep"
        pane {
            Section {
                Picker(selection: m.outStr("format")) {
                    Text("Keep each file’s").tag("keep")
                    Divider()
                    Text("FLAC").tag("flac")
                    Text("AIFF").tag("aiff")
                    Text("WAV").tag("wav")
                    Text("MP3").tag("mp3")
                } label: {
                    Text("Format")
                    hint(Self.hints[format] ?? "")
                }
                if format == "mp3" {
                    Picker("Quality", selection: m.outStr("mp3")) {
                        Text("320 kbps").tag("cbr320")
                        Text("256 kbps").tag("cbr256")
                        Text("192 kbps").tag("cbr192")
                        Text("V0 (about 245 kbps)").tag("v0")
                        Text("V2 (about 190 kbps)").tag("v2")
                    }
                } else {
                    Picker("Bit depth", selection: m.outOptional("bitDepth")) {
                        Text("Same as source").tag("keep")
                        Text("16-bit").tag("16")
                        Text("24-bit").tag("24")
                    }
                }
                Picker(selection: m.outOptional("sampleRate")) {
                    Text("Same as source").tag("keep")
                    Text("44.1 kHz").tag("44100")
                    Text("48 kHz").tag("48000")
                    if format != "mp3" { Text("96 kHz").tag("96000") }
                } label: {
                    Text("Sample rate")
                    hint("Older players go up to 48 kHz; the CDJ-2000NXS2 and CDJ-3000 up to 96 kHz.")
                }
                Toggle(isOn: Binding(get: { (m.output["convertLossy"] as? Bool) ?? false }, set: { m.setOutput("convertLossy", $0) })) {
                    Text("Also convert MP3 and AAC")
                    hint("They don’t sound better as FLAC or WAV, only bigger.")
                }
                .disabled(format == "keep")
            } header: {
                Text("One format for every file")
            } footer: {
                hint("Converted files get their tags and cover again. On the open stick, the converted file replaces the original.")
            }
        }
    }
}

struct AnalysisPane: View {
    @ObservedObject var m: SettingsModel
    var body: some View {
        pane {
            Section("Tempo") {
                LabeledContent {
                    TextField("Lowest BPM", value: m.num("minBpm"), format: .number).labelsHidden().frame(width: 70).multilineTextAlignment(.trailing)
                } label: { Text("Lowest BPM"); hint("Slower results are doubled.") }
                LabeledContent {
                    TextField("Highest BPM", value: m.num("maxBpm"), format: .number).labelsHidden().frame(width: 70).multilineTextAlignment(.trailing)
                } label: { Text("Highest BPM"); hint("Faster results are halved.") }
                Toggle(isOn: m.bool("roundBpm")) {
                    Text("Round to whole BPM")
                    hint("127.98 becomes 128 when it’s that close, so grids don’t drift.")
                }
            }
        }
    }
}

struct MusicService {
    let id: String, name: String, detail: String
    /// Settings keys for a client ID and the keychain name of its secret; nil when nothing is needed.
    var idKey: String? = nil, secret: String? = nil
    var signup: String? = nil, steps: String = ""
    var available = true
    /// Signs in in the browser instead (the keychain name of what it saves).
    var signIn: String? = nil
    /// The native action that starts that sign-in.
    var signInAction: String? = nil
}

let musicServices: [MusicService] = [
    .init(id: "spotify", name: "Spotify", detail: "Sign in for long and private playlists. Public ones up to 100 tracks work without.", signIn: "spotifyRefreshToken", signInAction: "connectSpotify"),
    .init(id: "deezer", name: "Deezer", detail: "Playlists, albums and matching. No account needed."),
    .init(id: "applemusic", name: "Apple Music", detail: "Matching and covers. No account needed."),
    .init(id: "soundcloud", name: "SoundCloud", detail: "Public sets and tracks work without an app. Your own app, for private sets, needs SoundCloud Artist Pro.", idKey: "soundcloudClientId", secret: "soundcloudClientSecret",
          signup: "https://soundcloud.com/you/apps", steps: "SoundCloud lets only Artist Pro subscribers register an app. With one, register it, then copy its Client ID and Client secret here."),
    .init(id: "soundcloud", name: "SoundCloud", detail: "Public playlists work without an account. Sign in for your private ones.",
          signIn: "soundcloudRefreshToken", signInAction: "connectSoundCloud"),
    .init(id: "tidal", name: "TIDAL", detail: "Not supported yet.", available: false),
    .init(id: "qobuz", name: "Qobuz", detail: "Not supported yet.", available: false),
]

/// SoundCloud has two ways in (your own app, or signing in through the helper); show only the one in use.
func shownServices(soundcloudSignIn: Bool) -> [MusicService] {
    // Services that aren't supported yet stay hidden until they are.
    musicServices.filter { $0.available && ($0.id != "soundcloud" || ($0.signIn != nil) == soundcloudSignIn) }
}

final class Connecting: ObservableObject { @Published var service: MusicService? }

struct ServiceRow: View {
    let service: MusicService
    @ObservedObject var m: SettingsModel
    @ObservedObject var connecting: Connecting

    var connected: Bool {
        guard let k = service.idKey, let sec = service.secret else { return false }
        return !((m.s[k] as? String) ?? "").isEmpty && m.has(sec)
    }

    var body: some View {
        HStack(spacing: 12) {
            BrandTile(id: service.id).opacity(service.available ? 1 : 0.45)
            VStack(alignment: .leading, spacing: 2) {
                Text(service.name)
                Text(service.signIn.map { m.has($0) } == true ? "Signed in. Your playlists import through your account." : connected ? "Connected with your app." : service.detail).font(.callout).foregroundStyle(.secondary)
            }
            Spacer()
            if let token = service.signIn {
                if m.has(token) {
                    Label("Connected", systemImage: "checkmark.circle.fill").labelStyle(.iconOnly).foregroundStyle(.green).help("Signed in")
                    Button("Sign Out") { send("secret", ["name": token, "value": ""]) }
                } else {
                    Button("Sign In…") { send("action", ["id": service.signInAction ?? "connectSpotify"]) }
                }
            } else if service.idKey != nil {
                if connected {
                    Label("Connected", systemImage: "checkmark.circle.fill").labelStyle(.iconOnly).foregroundStyle(.green).help("Connected")
                    Button("Edit…") { connecting.service = service }
                } else {
                    Button("Connect…") { connecting.service = service }
                }
            } else if service.available {
                Image(systemName: "checkmark.circle.fill").foregroundStyle(.secondary).help("Ready")
            }
        }
        .padding(.vertical, 2)
    }
}

struct ConnectSheet: View {
    let service: MusicService
    @ObservedObject var m: SettingsModel
    let done: () -> Void
    @StateObject private var secret = TextBox()

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack(spacing: 14) {
                BrandTile(id: service.id, size: 48)
                VStack(alignment: .leading, spacing: 2) {
                    Text("Connect \(service.name)").font(.title3.weight(.semibold))
                    Text(service.steps).font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                }
            }
            if let url = service.signup.flatMap(URL.init(string:)) {
                Button { NSWorkspace.shared.open(url) } label: { Label("Open \(service.name) for Developers", systemImage: "arrow.up.right.square") }
            }
            Form {
                TextField("Client ID", text: m.str(service.idKey ?? ""))
                SecureField("Client secret", text: $secret.value, prompt: Text(m.has(service.secret ?? "") ? "Saved in your keychain" : ""))
            }
            .formStyle(.grouped)
            .scrollDisabled(true)
            .frame(height: 120)
            HStack {
                if m.has(service.secret ?? "") {
                    Button("Disconnect", role: .destructive) {
                        m.s[service.idKey ?? ""] = ""
                        send("settings", m.s)
                        send("secret", ["name": service.secret ?? "", "value": ""])
                        done()
                    }
                }
                Spacer()
                Button("Cancel", action: done).keyboardShortcut(.cancelAction)
                Button("Done") {
                    if !secret.value.isEmpty { send("secret", ["name": service.secret ?? "", "value": secret.value.trimmingCharacters(in: .whitespacesAndNewlines)]) }
                    done()
                }
                .keyboardShortcut(.defaultAction)
                .buttonStyle(.borderedProminent)
            }
        }
        .padding(20)
        .frame(width: 440)
    }
}

struct ServicesPane: View {
    @ObservedObject var m: SettingsModel
    @StateObject private var connecting = Connecting()
    var body: some View {
        pane {
            Section {
                // SoundCloud: the sign-in when this build has Deckprep's helper, else your own app.
                ForEach(shownServices(soundcloudSignIn: m.soundcloudSignIn).filter { $0.id != "soundcloud" }, id: \.name) {
                    ServiceRow(service: $0, m: m, connecting: connecting)
                }
            } header: { Text("Music services") } footer: {
                hint("Import a playlist with File → Import and a link from any connected service.")
            }
            Section {
                ForEach(shownServices(soundcloudSignIn: m.soundcloudSignIn).filter { $0.id == "soundcloud" }, id: \.name) {
                    ServiceRow(service: $0, m: m, connecting: connecting)
                }
                TextField("Profile", text: m.str("soundcloudProfile"), prompt: Text("soundcloud.com/yourname"))
                LabeledContent {
                    Button("Look Up SoundCloud") { send("action", ["id": "soundcloudLookup"]) }
                        .disabled(((m.s["soundcloudProfile"] as? String) ?? "").isEmpty)
                } label: {
                    Text("Covers and playlists")
                    hint("Your sets become playlists, and matching files take their covers and details.")
                }
            } header: { Text("SoundCloud") } footer: {
                hint("Reads your public sets and tracks from soundcloud.com, no account or app needed. With an online AI set up under AI (Claude, ChatGPT, Gemini, Mistral or OpenRouter), it also searches the web for sets the pages leave out.")
            }
            Section {
                Picker(selection: Binding(get: { String(format: "%g", (m.s["autoApplyScore"] as? NSNumber)?.doubleValue ?? 0.95) },
                                          set: { m.s["autoApplyScore"] = Double($0) ?? 0.95; send("settings", m.s) })) {
                    Text("Never").tag("1.01")
                    Text("95% sure").tag("0.95")
                    Text("90% sure").tag("0.9")
                    Text("80% sure").tag("0.8")
                } label: { Text("Fill in matches"); hint("Find Info searches Deezer and Apple Music. A match this sure is filled in for you to review.") }
            } header: { Text("Matching") }
        }
        .sheet(isPresented: Binding(get: { connecting.service != nil }, set: { if !$0 { connecting.service = nil } })) {
            if let s = connecting.service { ConnectSheet(service: s, m: m) { connecting.service = nil } }
        }
    }
}

struct AIProvider {
    let id: String, name: String, secret: String?, model: String, url: String, note: String
}

let aiProviders: [AIProvider] = [
    .init(id: "apple", name: "Apple Intelligence", secret: nil, model: "", url: "", note: "Runs on this Mac with Apple’s on-device model. No key, and nothing leaves your computer."),
    .init(id: "claude", name: "Claude", secret: "anthropicApiKey", model: "claude-opus-5-6", url: "", note: "Key from platform.claude.com. Claude Opus 5.6 needs 30-day data retention; use claude-opus-5-5 under zero data retention."),
    .init(id: "openai", name: "ChatGPT", secret: "openaiApiKey", model: "gpt-5", url: "https://api.openai.com/v1", note: "Continue with ChatGPT to use your Plus or Pro plan, or use a key from platform.openai.com."),
    .init(id: "gemini", name: "Gemini", secret: "geminiApiKey", model: "gemini-2.5-flash", url: "https://generativelanguage.googleapis.com/v1beta/openai", note: "Key from aistudio.google.com."),
    .init(id: "openrouter", name: "OpenRouter", secret: "openrouterApiKey", model: "openrouter/auto", url: "https://openrouter.ai/api/v1", note: "One account for Claude, ChatGPT, Gemini, Mistral and more. Sign in and the key is saved for you."),
    .init(id: "mistral", name: "Mistral", secret: "mistralApiKey", model: "mistral-medium-latest", url: "https://api.mistral.ai/v1", note: "Key from console.mistral.ai, the same one Mistral Vibe uses."),
    .init(id: "ollama", name: "Ollama (on this Mac)", secret: nil, model: "llama3.2", url: "http://localhost:11434/v1", note: "Runs on this Mac. Nothing leaves your computer."),
    .init(id: "lmstudio", name: "LM Studio (on this Mac)", secret: nil, model: "", url: "http://localhost:1234/v1", note: "Start the server in LM Studio’s Developer tab. Nothing leaves your computer."),
    .init(id: "omlx", name: "oMLX (on this Mac)", secret: "omlxApiKey", model: "", url: "http://127.0.0.1:8000/v1", note: "Runs on this Mac with MLX. The key is in oMLX’s settings; the model is the name oMLX lists. Nothing leaves your computer."),
    .init(id: "custom", name: "Other (OpenAI-compatible)", secret: "customApiKey", model: "", url: "", note: "Any server that speaks the OpenAI chat API, such as OpenRouter, Groq or a local agent."),
]

/// The AI providers as tiles with their marks, for picking at a glance (the tour).
struct ProviderTiles: View {
    @ObservedObject var m: SettingsModel
    let ids: [String]
    var body: some View {
        let id = (m.s["aiProvider"] as? String) ?? "apple"
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 10), count: 4), spacing: 10) {
            ForEach(aiProviders.filter { ids.contains($0.id) }, id: \.id) { p in
                let on = p.id == id
                Button { selectProvider(p.id, m) } label: {
                    VStack(spacing: 8) {
                        BrandTile(id: p.id, size: 40)
                        Text(p.name.replacingOccurrences(of: " (on this Mac)", with: ""))
                            .font(.callout)
                            .lineLimit(1)
                            .minimumScaleFactor(0.8)
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 12)
                    .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(on ? Color.accentColor.opacity(0.14) : Color.primary.opacity(0.04)))
                    .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(on ? Color.accentColor : Color.primary.opacity(0.08), lineWidth: on ? 2 : 1))
                    .contentShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
        .padding(.vertical, 4)
    }
}

func selectProvider(_ v: String, _ m: SettingsModel) {
    let n = aiProviders.first { $0.id == v } ?? aiProviders[0]
    m.s["aiProvider"] = v
    m.s["aiModel"] = n.model
    m.s["aiBaseUrl"] = n.url
    send("settings", m.s)
}

struct AIPane: View {
    @ObservedObject var m: SettingsModel
    /// Hides the pop-up, when the tour shows ProviderTiles above the pane instead.
    var tiles: Bool? = nil
    var body: some View {
        let id = (m.s["aiProvider"] as? String) ?? "apple"
        let p = aiProviders.first { $0.id == id } ?? aiProviders[0]
        pane {
            Section {
                if tiles == nil {
                Picker(selection: Binding(get: { id }, set: { selectProvider($0, m) })) {
                    ForEach(aiProviders, id: \.id) { Text($0.name).tag($0.id) }
                } label: {
                    HStack(spacing: 12) {
                        BrandTile(id: id)
                        Text("Provider")
                    }
                }
                }
                if id == "openrouter" {
                    let signedIn = m.secrets.contains("openrouterApiKey")
                    LabeledContent {
                        Button(signedIn ? "Sign In Again…" : "Sign In with OpenRouter…") { send("action", ["id": "connectOpenRouter"]) }
                    } label: {
                        Text("Account")
                        hint(signedIn ? "Signed in. The key is in your keychain." : "Opens OpenRouter in your browser.")
                    }
                } else if id == "openai" {
                    // OpenAI's sign-in for open-source apps: Fix Names runs on the ChatGPT plan.
                    let signedIn = m.secrets.contains("chatgptLogin")
                    LabeledContent {
                        HStack {
                            if signedIn {
                                Link("Manage Usage", destination: URL(string: "https://chatgpt.com/settings/usage")!)
                                Button("Sign Out") { send("secret", ["name": "chatgptLogin", "value": ""]) }
                            } else {
                                Button("Continue with ChatGPT…") { send("action", ["id": "connectChatGpt"]) }
                            }
                        }
                    } label: {
                        Text("Account")
                        hint(signedIn ? "Using your ChatGPT plan." : "Use your ChatGPT Plus or Pro plan, or an API key below.")
                    }
                    if !signedIn, let secret = p.secret {
                        Secret(name: secret, title: "API key", model: m)
                    }
                } else if let secret = p.secret {
                    Secret(name: secret, title: "API key", model: m)
                }
                if id == "ollama" || id == "lmstudio" {
                    LabeledContent("On this Mac") {
                        Button("Find Running Server") { send("action", ["id": "findLocalAi"]) }
                    }
                }
                if id == "custom" || id == "ollama" || id == "lmstudio" || id == "omlx" {
                    TextField("Server", text: m.str("aiBaseUrl"), prompt: Text("http://localhost:8080/v1"))
                }
                if id == "apple" {
                    LabeledContent("Status") {
                        let st = appleAIStatus()
                        Label(st.isEmpty ? "Ready" : st, systemImage: st.isEmpty ? "checkmark.circle.fill" : "exclamationmark.circle")
                            .foregroundStyle(st.isEmpty ? Color.green : Color.secondary)
                    }
                } else {
                TextField("Model", text: m.str("aiModel"), prompt: Text(p.model.isEmpty ? "Model name" : p.model))
                }
                LabeledContent("Connection") {
                    Button("Test") { send("action", ["id": "testAi"]) }
                }
            } header: {
                if tiles == nil { Text("AI for Fix Names") }
            } footer: {
                hint("\(p.note) Optional: tempo, key and matching work without it. Fix Names sends file names and tags, never audio.")
            }
        }
    }
}

struct PrivacyPane: View {
    @ObservedObject var m: SettingsModel
    var body: some View {
        pane {
            Section {
                Toggle(isOn: m.bool("online")) {
                    Text("Look up details online")
                    hint("Find Info sends artist and title to Deezer and Apple Music. Playlist links go to Spotify or SoundCloud.")
                }
                Toggle(isOn: m.bool("checkUpdates")) {
                    Text("Check for updates")
                    hint("Asks GitHub for a new version when the app starts.")
                }
            } header: { Text("Online") } footer: {
                // The link under the text, leading, as a footer's Learn More link sits in System Settings.
                VStack(alignment: .leading, spacing: 4) {
                    hint("Tempo, key and waveforms are always worked out on this Mac. No account, analytics or tracking.")
                    Button("What Leaves Your Mac…") { send("action", ["id": "privacyHelp"]) }.buttonStyle(.link).font(.callout)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            Section("Saved on this computer") {
                LabeledContent {
                    Button("Remove All…") { confirmForget() }.disabled(m.secrets.isEmpty)
                } label: {
                    Text("Keys and passwords")
                    hint(m.secrets.isEmpty ? "None saved." : "\(m.secrets.count) in your keychain.")
                }
                LabeledContent {
                    Button("Empty Cache") { send("action", ["id": "clearCache"]) }.disabled(m.cacheSize == 0)
                } label: {
                    Text("Cover and lookup cache")
                    hint(m.cacheSize < 0 ? "Covers and results kept to save time." : m.cacheSize == 0 ? "Empty." : "\(ByteCountFormatter.string(fromByteCount: m.cacheSize, countStyle: .file)) of covers and results.")
                }
            }
            Section {
                LabeledContent("Backups before every Apply") {
                    Label("Always on", systemImage: "checkmark.circle.fill").foregroundStyle(.secondary)
                }
            } header: { Text("Your stick") } footer: {
                hint("Each Apply first copies the stick’s library to PIONEER/DECKPREP/backup-…, and files are written under a temporary name before they replace the original.")
            }
        }
    }

    private func confirmForget() {
        let a = NSAlert()
        a.messageText = "Remove all saved keys?"
        a.informativeText = "The API keys and client secrets you saved are removed from your keychain. You can add them again later."
        a.alertStyle = .warning
        a.addButton(withTitle: "Remove").hasDestructiveAction = true
        a.addButton(withTitle: "Cancel")
        if let w = SettingsController.shared.window {
            a.beginSheetModal(for: w) { if $0 == .alertFirstButtonReturn { send("action", ["id": "forgetSecrets"]) } }
        }
    }
}

struct UpdatesPane: View {
    @ObservedObject var m: SettingsModel
    var body: some View {
        pane {
            Section {
                LabeledContent("Version", value: m.version)
                Toggle(isOn: m.bool("checkUpdates")) { Text("Check automatically"); hint("When the app starts.") }
                LabeledContent("Check now") { Button("Check for Updates") { send("action", ["id": "checkUpdates"]) } }
            } header: { Text("Updates") } footer: {
                hint("New releases come from GitHub, signed, and install only when you say so.")
            }
        }
    }
}

// MARK: - Window

final class SettingsController: NSObject, NSWindowDelegate {
    static let shared = SettingsController()
    let model = SettingsModel()
    var window: NSWindow?
    private var tabs: PaneTabs?

    static let panes: [(id: String, label: String, symbol: String)] = [
        ("general", "General", "gearshape"),
        ("display", "View", "rectangle.split.3x1"),
        ("output", "File Format", "waveform"),
        ("analysis", "Analysis", "metronome"),
        ("services", "Services", "link"),
        ("ai", "AI", "sparkles"),
        ("privacy", "Privacy", "hand.raised"),
        ("updates", "Updates", "arrow.triangle.2.circlepath"),
    ]

    func update(_ v: [String: Any]) { model.load(v) }

    func show(_ v: [String: Any], pane: String) {
        model.load(v)
        if window == nil { build() }
        if let i = Self.panes.firstIndex(where: { $0.id == pane }) { tabs?.selectedTabViewItemIndex = i }
        window?.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    func paneView(_ id: String) -> AnyView { view(for: id) }

    private func view(for id: String) -> AnyView {
        switch id {
        case "display": AnyView(DisplayPane(m: model))
        case "output": AnyView(FormatPane(m: model))
        case "analysis": AnyView(AnalysisPane(m: model))
        case "services": AnyView(ServicesPane(m: model))
        case "ai": AnyView(AIPane(m: model))
        case "privacy": AnyView(PrivacyPane(m: model))
        case "updates": AnyView(UpdatesPane(m: model))
        default: AnyView(GeneralPane(m: model))
        }
    }

    private func build() {
        let t = PaneTabs()
        t.tabStyle = .toolbar
        for p in Self.panes {
            let host = NSHostingController(rootView: AnyView(AccentTinted(content: view(for: p.id))))
            host.title = p.label
            host.sizingOptions = [.preferredContentSize]
            let item = NSTabViewItem(viewController: host)
            item.label = p.label
            item.image = NSImage(systemSymbolName: p.symbol, accessibilityDescription: p.label)
            item.identifier = p.id
            t.addTabViewItem(item)
        }
        let w = NSWindow(contentViewController: t)
        w.styleMask = [.titled, .closable]
        w.toolbarStyle = .preference
        w.isReleasedWhenClosed = false
        w.delegate = self
        w.center()
        w.setFrameAutosaveName("DeckprepSettings")
        tabs = t
        window = w
        t.fit(animated: false)
    }

    func windowWillClose(_ notification: Notification) {}
}

/// Tabs that title the window after the pane and resize it to fit, as System Settings-era prefs do.
final class PaneTabs: NSTabViewController {
    override func tabView(_ tabView: NSTabView, didSelect tabViewItem: NSTabViewItem?) {
        super.tabView(tabView, didSelect: tabViewItem)
        fit(animated: true)
    }

    func fit(animated: Bool) {
        guard let w = view.window, let item = tabView.selectedTabViewItem, let vc = item.viewController else { return }
        w.title = item.label
        let size = vc.preferredContentSize.height > 0 ? vc.preferredContentSize : vc.view.fittingSize
        let maxH = (w.screen?.visibleFrame.height ?? 900) * 0.85
        let content = NSSize(width: max(size.width, 600), height: min(max(size.height, 120), maxH))
        var frame = w.frameRect(forContentRect: NSRect(origin: .zero, size: content))
        frame.origin = NSPoint(x: w.frame.minX, y: w.frame.maxY - frame.height)
        w.setFrame(frame, display: true, animate: animated)
    }
}

/// Lays out one pane in a window and returns its size. For `swift run PaneProbe`.
@MainActor
public func probePane(_ id: String) -> NSSize {
    setvbuf(stdout, nil, _IONBF, 0)
    let root: AnyView
    switch id {
    case "text": root = AnyView(Text("x"))
    case "form": root = AnyView(Form { Text("x") })
    case "grouped": root = AnyView(Form { Section("A") { Text("x") } }.formStyle(.grouped))
    case "pane": root = AnyView(pane { Section("A") { Text("x") } })
    default: root = SettingsController.shared.paneView(id)
    }
    let host = NSHostingController(rootView: root)
    host.sizingOptions = [.preferredContentSize]
    let w = NSWindow(contentViewController: host)
    w.layoutIfNeeded()
    return host.view.fittingSize
}

/// The accent colours, in System Settings' order, then Deckprep's own lime.
private let accents: [(String, String, Color)] = [
    ("blue", "Blue", Color(nsColor: .systemBlue)), ("purple", "Purple", Color(nsColor: .systemPurple)),
    ("pink", "Pink", Color(nsColor: .systemPink)), ("red", "Red", Color(nsColor: .systemRed)),
    ("orange", "Orange", Color(nsColor: .systemOrange)), ("yellow", "Yellow", Color(nsColor: .systemYellow)),
    ("green", "Green", Color(nsColor: .systemGreen)), ("graphite", "Graphite", Color(nsColor: .systemGray)),
    ("deckprep", "Deckprep", AppAccent.brand),
]

/// A row of colour dots like System Settings → Appearance: the first, multicoloured, follows
/// the Mac; the chosen dot gets a ring and its name below.
private struct AccentDots: View {
    @Binding var selection: String
    private static let dot: CGFloat = 20
    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            option("system", "System", AnyShapeStyle(AngularGradient(colors: [.red, .orange, .yellow, .green, .blue, .purple, .pink, .red], center: .center)))
            ForEach(accents, id: \.0) { id, name, colour in option(id, name, AnyShapeStyle(colour)) }
        }
    }
    private func option(_ id: String, _ name: String, _ fill: AnyShapeStyle) -> some View {
        let on = selection == id || (id == "system" && selection.isEmpty)
        return Button { selection = id } label: {
            VStack(spacing: 4) {
                Circle()
                    .fill(fill)
                    .overlay(Circle().strokeBorder(.black.opacity(0.12), lineWidth: 0.5))
                    .frame(width: Self.dot, height: Self.dot)
                    .padding(3)
                    .overlay(Circle().strokeBorder(on ? Color.accentColor : .clear, lineWidth: 2))
                Text(name).font(.caption).foregroundStyle(.secondary).fixedSize().opacity(on ? 1 : 0)
                    .frame(width: Self.dot + 6)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help(name)
        .accessibilityLabel(name)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}
