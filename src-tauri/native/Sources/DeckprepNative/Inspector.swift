// The track inspector on macOS: a SwiftUI grouped Form laid over the web view's inspector column,
// as in Music's song info and Finder's inspector. The web view sends what to show (already worded)
// and where its column is; edits go back as "inspector" events.
import AppKit
import SwiftUI
import UniformTypeIdentifiers

struct IFrame: Codable { let x, y, width, height: Double }
struct IKey: Codable, Hashable { let value, label: String }
struct IRow: Codable, Hashable { let label, value: String; var check: String? }
struct INotice: Codable, Hashable { let tone, text: String }
struct ILoudness: Codable, Hashable { let lufs: Double; let peak: Double?; let median: Double? }
struct IQRange: Codable, Hashable { let fraction: Double; let text, tone: String }
struct IQCheck: Codable, Hashable { let label, state: String }
struct IQAdvice: Codable, Hashable { let text: String; let serious: Bool }
/// The Quality card, worked out in quality.ts (qualityView).
struct IQuality: Codable, Hashable {
    let grade, tone, format: String
    let tier: Int
    let range: IQRange?
    let checks: [IQCheck]
    let advice: [IQAdvice]
    let checked: Bool
}
struct ICue: Codable, Hashable { let slot: Int; let letter, time, comment: String; var ms: Double? = nil }
struct ICand: Codable, Hashable { let index: Int; let title, detail, source: String; let pct: Int; let art: String? }

struct IOne: Codable {
    let id, title, artist, meta, path, stickPath: String
    let art: String?
    let artNew: Bool
    let fields: [String: String]
    let was: [String: String]
    let canRevert: Bool
    let candidates: [ICand]
    let analysis: [IRow]
    let notices: [INotice]
    let file: [IRow]
    let skip: Bool
    var cues: [ICue]? = nil
    /// 400 columns of low, mid, high (0–255), base64.
    var wave: String? = nil
    var cueLoaded: Bool? = nil
    /// This track is the one playing (not paused).
    var playing: Bool? = nil
    var cueFree: Bool? = nil
    var durationMs: Double? = nil
    var cueChecking: String? = nil
    var favorite: Bool? = nil
    var loudness: ILoudness? = nil
    var quality: [String]? = nil
    var qualityChecked: Bool? = nil
    var qualityView: IQuality? = nil
}

struct IMany: Codable {
    let ids: [String]
    let common: [String: String]
    let mixed: [String]
    let skipped: Int
}

struct IView: Codable {
    let visible: Bool
    let frame: IFrame?
    let busy: Bool?
    let keys: [IKey]?
    let one: IOne?
    let many: IMany?
    /// Sections turned off in Settings → View ("album", "sound", "cues", "more", …).
    var hidden: [String]? = nil
}

final class InspectorModel: ObservableObject {
    @Published var view: IView?
    /// What the fields show, as typed.
    @Published var draft: [String: String] = [:]
    private var draftFor = ""
    /// Fields typed in and not yet sent, or sent and not yet back from the web view.
    private var dirty: Set<String> = []
    private var timers: [String: Timer] = [:]

    func apply(_ v: IView) {
        let id = v.one?.id ?? (v.many?.ids.joined(separator: "|") ?? "")
        let incoming = v.one?.fields ?? v.many?.common ?? [:]
        if id != draftFor {
            draftFor = id
            dirty = []
            timers.values.forEach { $0.invalidate() }
            timers = [:]
            draft = incoming
        } else {
            for (k, value) in incoming where !dirty.contains(k) { draft[k] = value }
            for k in draft.keys where incoming[k] == nil && !dirty.contains(k) { draft[k] = nil }
        }
        view = v
    }

    func binding(_ k: String) -> Binding<String> {
        Binding(get: { self.draft[k] ?? "" }, set: { value in
            guard value != self.draft[k] ?? "" else { return }
            self.draft[k] = value
            self.dirty.insert(k)
            // Saved once typing pauses, as Music does; Return saves at once.
            self.timers[k]?.invalidate()
            self.timers[k] = Timer.scheduledTimer(withTimeInterval: 0.8, repeats: false) { [weak self] _ in self?.commit(k) }
        })
    }

    func commit(_ k: String) {
        timers[k]?.invalidate()
        timers[k] = nil
        guard dirty.contains(k) else { return }
        let value = draft[k] ?? ""
        if let one = view?.one {
            send("inspector", ["op": "edit", "id": one.id, "field": k, "value": value])
        } else if let many = view?.many {
            send("inspector", ["op": "bulk", "ids": many.ids, "field": k, "value": value])
        }
        // Let the web view's answer settle before taking its values again.
        DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak self] in
            if self?.timers[k] == nil { self?.dirty.remove(k) }
        }
    }

    func op(_ name: String, _ extra: [String: Any] = [:]) {
        var p = extra
        p["op"] = name
        if p["id"] == nil, let one = view?.one { p["id"] = one.id }
        send("inspector", p)
    }

    /// An image or an image link from the pasteboard (or a drop) becomes the cover.
    func takeCover(from pb: NSPasteboard) {
        if let img = NSImage(pasteboard: pb), let png = Self.png(img) {
            op("artData", ["data": png.base64EncodedString()])
        } else if let s = pb.string(forType: .string)?.trimmingCharacters(in: .whitespacesAndNewlines), s.hasPrefix("http") {
            op("artUrl", ["url": s])
        }
    }

    func takeCover(from providers: [NSItemProvider]) -> Bool {
        guard let p = providers.first else { return false }
        if p.hasItemConformingToTypeIdentifier(UTType.fileURL.identifier) {
            _ = p.loadObject(ofClass: URL.self) { url, _ in
                guard let url, let data = try? Data(contentsOf: url), let img = NSImage(data: data), let png = Self.png(img) else { return }
                DispatchQueue.main.async { self.op("artData", ["data": png.base64EncodedString()]) }
            }
            return true
        }
        if p.canLoadObject(ofClass: NSImage.self) {
            _ = p.loadObject(ofClass: NSImage.self) { img, _ in
                guard let img = img as? NSImage, let png = Self.png(img) else { return }
                DispatchQueue.main.async { self.op("artData", ["data": png.base64EncodedString()]) }
            }
            return true
        }
        return false
    }

    static func png(_ img: NSImage) -> Data? {
        guard let tiff = img.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff) else { return nil }
        return rep.representation(using: .png, properties: [:])
    }
}

final class InspectorController {
    static let shared = InspectorController()
    let model = InspectorModel()
    private var host: InspectorHost?

    func update(_ data: Data) {
        guard let v = try? JSONDecoder().decode(IView.self, from: data) else { return }
        guard v.visible, let f = v.frame, let cv = MainToolbar.shared.window?.contentView else {
            host?.isHidden = true
            return
        }
        if host == nil {
            let h = InspectorHost(rootView: AccentTinted(content: InspectorRoot(m: model)))
            if #available(macOS 13, *) { h.sizingOptions = [] }
            h.autoresizingMask = [.minXMargin, .height]
            cv.addSubview(h, positioned: .above, relativeTo: nil)
            host = h
        }
        guard let h = host else { return }
        h.isHidden = false
        let y = cv.isFlipped ? f.y : cv.bounds.height - f.y - f.height
        let frame = NSRect(x: f.x, y: y, width: f.width, height: f.height)
        if h.frame != frame { h.frame = frame }
        model.apply(v)
    }
}

/// The inspector floats over the web view, whose tooltips cover the whole window: the last
/// web tooltip (say, a format cell's) would stay up over the inspector and hide its own.
/// Moving the pointer here tells the web view too, so it finds nothing with a tooltip under
/// it (the inspector's empty placeholder) and lets the inspector's tooltips show.
final class InspectorHost: NSHostingView<AccentTinted<InspectorRoot>> {
    private var tracking: NSTrackingArea?
    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let t = tracking { removeTrackingArea(t) }
        let t = NSTrackingArea(rect: .zero, options: [.mouseEnteredAndExited, .mouseMoved, .activeInKeyWindow, .inVisibleRect], owner: self, userInfo: nil)
        addTrackingArea(t)
        tracking = t
    }
    private var web: NSView? {
        func isWeb(_ v: NSView) -> Bool { String(describing: type(of: v)).contains("WKWebView") }
        guard let sv = superview else { return nil }
        // Either the web view is the content view itself, or one of its subviews.
        return isWeb(sv) ? sv : sv.subviews.first { $0 !== self && isWeb($0) }
    }
    override func mouseEntered(with event: NSEvent) {
        super.mouseEntered(with: event)
        web?.mouseMoved(with: event)
    }
    override func mouseMoved(with event: NSEvent) {
        super.mouseMoved(with: event)
        web?.mouseMoved(with: event)
    }
}

struct InspectorRoot: View {
    @ObservedObject var m: InspectorModel
    var body: some View {
        Group {
            if let one = m.view?.one {
                OneTrack(m: m, t: one, keys: m.view?.keys ?? [], busy: m.view?.busy ?? false)
            } else if let many = m.view?.many {
                ManyTracks(m: m, t: many)
            } else {
                Text("No Selection")
                    .font(.title3)
                    .foregroundStyle(.tertiary)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

/// A text row: the label (with what the file says now, if that differs), the field trailing.
private struct FieldRow: View {
    @ObservedObject var m: InspectorModel
    let key: String
    let label: String
    var was: String?
    var prompt = "—"
    var body: some View {
        TextField(text: m.binding(key), prompt: Text(prompt)) {
            VStack(alignment: .leading, spacing: 1) {
                Text(label)
                if let was { Text("Was \(was.isEmpty ? "empty" : was)").font(.caption).foregroundStyle(.secondary) }
            }
        }
        .multilineTextAlignment(.trailing)
        .onSubmit { m.commit(key) }
    }
}

private struct Cover: View {
    @ObservedObject var m: InspectorModel
    let t: IOne
    private var image: NSImage? { t.art.flatMap { NSImage(contentsOfFile: $0) } }
    var body: some View {
        VStack(spacing: 10) {
            ZStack {
                if let img = image {
                    Image(nsImage: img).resizable().scaledToFill()
                } else {
                    Rectangle().fill(.quaternary)
                    Image(systemName: "music.note").font(.system(size: 44, weight: .light)).foregroundStyle(.tertiary)
                }
            }
            .frame(width: 190, height: 190)
            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
            .shadow(color: .black.opacity(0.18), radius: 8, y: 3)
            // A glow in the cover's own colours, as in Music and Spotify: the cover again,
            // blown up and blurred behind it.
            .background {
                if let img = image {
                    Image(nsImage: img).resizable().scaledToFill()
                        .frame(width: 190, height: 190)
                        .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                        .scaleEffect(1.2)
                        .blur(radius: 44)
                        .saturation(1.15)
                        .opacity(0.35)
                        .allowsHitTesting(false)
                        .accessibilityHidden(true)
                }
            }
            .animation(.easeInOut(duration: 0.35), value: t.art)
            .onDrop(of: [.fileURL, .image], isTargeted: nil) { m.takeCover(from: $0) }
            .contextMenu {
                Button("Choose Cover…") { m.op("chooseArt") }
                Button("Paste Cover") { m.takeCover(from: .general) }
                if t.art != nil {
                    Divider()
                    Button(t.artNew ? "Undo New Cover" : "Remove Cover") { m.op("clearArt") }
                }
            }
            .help("Drop an image here, or right-click to choose or paste one.")
            .accessibilityLabel("Cover")

            VStack(spacing: 2) {
                Text(t.title).font(.headline).lineLimit(2).multilineTextAlignment(.center)
                Text(t.artist).foregroundStyle(.secondary).lineLimit(1)
                Text(t.meta).font(.caption).foregroundStyle(.tertiary).lineLimit(1)
            }
            HStack(spacing: 14) {
                let playing = t.playing ?? false
                Button { m.op("play") } label: {
                    Label(playing ? "Pause" : "Play", systemImage: playing ? "pause.fill" : "play.fill")
                        .frame(width: 34, height: 34)
                        .contentShape(Circle())
                }
                .help(playing ? "Pause" : "Play")
                .buttonStyle(Hovered(shape: Circle()))
                .coverGroup(Circle())
                // Favourite, as in Music: five stars and the "Favourites" playlist on the players.
                let fav = t.favorite ?? false
                Button { m.op("favorite", ["value": !fav]) } label: {
                    Label(fav ? "Favourite" : "Mark as Favourite", systemImage: fav ? "heart.fill" : "heart")
                        .foregroundStyle(fav ? AnyShapeStyle(Color.pink) : AnyShapeStyle(.primary))
                        .frame(width: 34, height: 34)
                        .contentShape(Circle())
                }
                .help(fav ? "Favourite: five stars and in “Favourites” on Pioneer and Engine DJ players. Click to remove." : "Mark as Favourite")
                .accessibilityAddTraits(fav ? .isSelected : [])
                .buttonStyle(Hovered(shape: Circle()))
                .coverGroup(Circle())
                // The cover's own buttons sit together, like a toolbar group, so the trash
                // reads as "remove this cover", not "delete the song".
                HStack(spacing: 0) {
                    Button { m.op("chooseArt") } label: {
                        Label("Choose Cover", systemImage: "photo").frame(width: 40, height: 28).contentShape(Capsule())
                    }
                    .help("Choose a cover…")
                    if t.art != nil {
                        Divider().frame(height: 16)
                        Button { m.op("clearArt") } label: {
                            Label(t.artNew ? "Undo New Cover" : "Remove Cover", systemImage: t.artNew ? "arrow.uturn.backward" : "trash")
                                .frame(width: 40, height: 28).contentShape(Capsule())
                        }
                        .help(t.artNew ? "Undo the new cover" : "Remove the cover (the song stays)")
                    }
                }
                .buttonStyle(Hovered(shape: Capsule()))
                // An inset like the toolbar's groups: the hovered button sits inside the capsule.
                .padding(3)
                .coverGroup(Capsule())
            }
            .labelStyle(.iconOnly)
            .font(.system(size: 15, weight: .medium))
            .controlSize(.large)
            .padding(.top, 4)
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 8)
        .padding(.bottom, 6)
    }
}

private extension View {
    /// A capsule of glass (or a bordered capsule before macOS 26) around grouped buttons.
    /// Same height for the round play button and the cover group, so they line up.
    @ViewBuilder func coverGroup<S: InsettableShape>(_ shape: S) -> some View {
        if #available(macOS 26, *) {
            self.glassEffect(.regular.interactive(), in: shape)
        } else {
            self.background(.regularMaterial, in: shape).overlay(shape.strokeBorder(.separator))
        }
    }
}

/// Paste a SoundCloud track link: its cover and details for this file, no account needed.
private final class LinkText: ObservableObject { @Published var value = "" }

private struct SoundCloudSection: View {
    @ObservedObject var m: InspectorModel
    let busy: Bool
    @StateObject private var link = LinkText()
    private var ok: Bool { link.value.range(of: "soundcloud.com/", options: .caseInsensitive) != nil }
    private func lookUp() { if ok && !busy { m.op("soundcloud", ["url": link.value.trimmingCharacters(in: .whitespacesAndNewlines)]) } }

    var body: some View {
        Section {
            // A search tool, not a field of the track: paste where the song lives, Deckprep reads it.
            HStack(spacing: 6) {
                Image(systemName: "link").foregroundStyle(.secondary)
                TextField("Find by link", text: $link.value, prompt: Text("Paste a SoundCloud link"))
                    .textFieldStyle(.plain)
                    .labelsHidden()
                    .onSubmit(lookUp)
                Button(action: lookUp) { Text(busy ? "Finding…" : "Find") }
                    .controlSize(.small)
                    .buttonStyle(.borderedProminent)
                    .disabled(!ok || busy)
                    .help("Takes the track’s cover, title, artist, genre and year from its SoundCloud page")
            }
        } header: {
            Text("Not Found?")
        } footer: {
            Text("Paste the song’s SoundCloud page and Deckprep takes its cover and details from there.")
                .font(.callout).foregroundStyle(.secondary)
        }
    }
}

private struct OneTrack: View {
    @ObservedObject var m: InspectorModel
    let t: IOne
    let keys: [IKey]
    let busy: Bool

    private func field(_ k: String, _ label: String) -> some View {
        FieldRow(m: m, key: k, label: label, was: t.was[k])
    }

    /// Shown unless turned off in Settings → View.
    private func on(_ section: String) -> Bool { !(m.view?.hidden ?? []).contains(section) }

    var body: some View {
        Form {
            Section {
                field("title", "Title")
                field("artist", "Artist")
                field("remixer", "Remixer")
            } header: {
                VStack(spacing: 14) {
                    Cover(m: m, t: t)
                    HStack {
                        Text("Track")
                        Spacer()
                        if t.canRevert {
                            Button("Revert") { m.op("revert") }
                                .buttonStyle(.link)
                                .help("Back to the tags in the file")
                        }
                    }
                }
            }
            if on("album") { Section("Album") {
                field("album", "Album")
                field("albumArtist", "Album Artist")
                field("trackNumber", "Track")
                field("discNumber", "Disc")
                field("year", "Year")
            } }
            if on("sound") { Section("Sound") {
                field("genre", "Genre")
                field("bpm", "BPM")
                Picker(selection: Binding(get: { m.draft["key"] ?? "" }, set: { v in
                    m.draft["key"] = v
                    m.op("edit", ["field": "key", "value": v])
                })) {
                    ForEach(keys, id: \.value) { Text($0.label).tag($0.value) }
                } label: {
                    VStack(alignment: .leading, spacing: 1) {
                        Text("Key")
                        if let was = t.was["key"] { Text("Was \(was.isEmpty ? "empty" : was)").font(.caption).foregroundStyle(.secondary) }
                    }
                }
                field("label", "Label")
            } }
            if on("cues") { Section {
                HotCuePads(m: m, t: t)
                HStack {
                    Button((t.cues ?? []).isEmpty ? "Suggest Hot Cues" : "Suggest Again") { m.op("suggestCues") }
                        .help("Sets A–H at the intro, drops, breakdowns and outro, found from the beat grid and waveform")
                    Spacer()
                    if let c = t.cueChecking {
                        Button("Stop Check (\(c))") { m.op("quickCheck", ["value": "stop"]) }
                    } else {
                        Button("Quick Check") { m.op("quickCheck") }
                            .help("Plays a few seconds from each hot cue, or from spots through the track")
                    }
                }
            } header: {
                Text("Hot Cues")
            } footer: {
                Text((t.cueLoaded ?? false) ? "Click an empty pad to set it here. Shift-1–8 sets, 1–8 jumps." : "Play the track to set hot cues. Shift-1–8 sets, 1–8 jumps.")
                    .font(.callout).foregroundStyle(.secondary)
            } }
            if on("more") { Section("More") {
                field("comment", "Comment")
                field("isrc", "ISRC")
            } }
            if on("matches"), !t.candidates.isEmpty {
                Section("Matches") {
                    ForEach(t.candidates, id: \.index) { c in
                        CandidateRow(c: c, busy: busy) { withArt in m.op("candidate", ["index": c.index, "withArt": withArt]) }
                    }
                }
            }
            SoundCloudSection(m: m, busy: busy).id(t.id)
            if on("analysis"), !t.analysis.isEmpty {
                Section("Analysis") {
                    ForEach(t.analysis, id: \.label) { r in
                        LabeledContent(r.label) {
                            HStack(spacing: 6) {
                                if let check = r.check {
                                    Text("Check by Ear")
                                        .font(.caption.weight(.medium))
                                        .foregroundStyle(.orange)
                                        .padding(.horizontal, 6).padding(.vertical, 1)
                                        .background(.orange.opacity(0.15), in: Capsule())
                                        .help(check)
                                }
                                Text(r.value).monospacedDigit()
                            }
                        }
                    }
                }
            }
            if on("loudness"), let l = t.loudness {
                Section("Loudness") { LoudnessMeter(l: l) }
            }
            if on("quality"), let q = t.qualityView {
                Section("Quality") { QualityCard(q: q, busy: busy) { m.op("check") } }
            } else if on("quality") { Section("Quality") {
                ForEach(t.quality ?? [], id: \.self) { q in
                    Label {
                        Text(q)
                    } icon: {
                        Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(.orange)
                    }
                }
                if t.qualityChecked ?? false {
                    if (t.quality ?? []).isEmpty {
                        Label("No problems found: full frequency range, no clipping, both channels.", systemImage: "checkmark.circle.fill")
                            .foregroundStyle(.secondary)
                    }
                } else {
                    LabeledContent("Not checked yet") {
                        Button("Check Audio") { m.op("check") }.disabled(busy)
                    }
                }
            } }
            if on("file") { Section {
                ForEach(t.notices, id: \.text) { n in
                    Label {
                        Text(n.text)
                    } icon: {
                        Image(systemName: n.tone == "red" ? "xmark.octagon.fill" : n.tone == "orange" ? "exclamationmark.triangle.fill" : "info.circle.fill")
                            .foregroundStyle(n.tone == "red" ? .red : n.tone == "orange" ? .orange : .blue)
                    }
                }
                ForEach(t.file, id: \.label) { r in LabeledContent(r.label, value: r.value) }
                LabeledContent("Where") {
                    HStack(spacing: 4) {
                        Text(t.stickPath).lineLimit(1).truncationMode(.head).help(t.stickPath)
                        Button { m.op("reveal") } label: { Image(systemName: "arrow.forward.circle.fill") }
                            .buttonStyle(.borderless)
                            .foregroundStyle(.secondary)
                            .help("Show in Finder")
                            .accessibilityLabel("Show in Finder")
                    }
                }
            } header: {
                Text("File")
            } }
            Section {
                Toggle("Leave Out When Applying", isOn: Binding(get: { t.skip }, set: { m.op("skip", ["value": $0]) }))
            } footer: {
                Text("When applying, this file and its library entry stay as they are.")
                    .font(.callout).foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
    }
}

private struct CandidateRow: View {
    let c: ICand
    let busy: Bool
    let use: (Bool) -> Void
    var body: some View {
        HStack(spacing: 10) {
            AsyncImage(url: c.art.flatMap(URL.init(string:))) { img in
                img.resizable().scaledToFill()
            } placeholder: {
                Rectangle().fill(.quaternary)
            }
            .frame(width: 40, height: 40)
            .clipShape(RoundedRectangle(cornerRadius: 5, style: .continuous))
            VStack(alignment: .leading, spacing: 2) {
                Text(c.title).lineLimit(1)
                if !c.detail.isEmpty { Text(c.detail).font(.caption).foregroundStyle(.secondary).lineLimit(1) }
                HStack(spacing: 4) {
                    Text("\(c.pct)%")
                        .font(.caption.weight(.semibold)).monospacedDigit()
                        .foregroundStyle(c.pct >= 90 ? .green : c.pct >= 70 ? .orange : .secondary)
                    Text(c.source).font(.caption).foregroundStyle(.secondary)
                }
            }
            Spacer(minLength: 4)
            Menu("Use") {
                Button("Use Details and Cover") { use(true) }.disabled(c.art == nil)
                Button("Use Details Only") { use(false) }
            } primaryAction: {
                use(c.art != nil)
            }
            .menuStyle(.button)
            .fixedSize()
            .disabled(busy)
        }
    }
}

private struct ManyTracks: View {
    @ObservedObject var m: InspectorModel
    let t: IMany
    private let fields: [(String, String)] = [("artist", "Artist"), ("albumArtist", "Album Artist"), ("album", "Album"), ("genre", "Genre"), ("label", "Label"), ("year", "Year")]
    var body: some View {
        Form {
            Section {
                ForEach(fields, id: \.0) { k, label in
                    FieldRow(m: m, key: k, label: label, prompt: t.mixed.contains(k) ? "Mixed" : "—")
                }
            } header: {
                VStack(spacing: 4) {
                    Image(systemName: "square.stack").font(.system(size: 40, weight: .light)).foregroundStyle(.secondary)
                        .frame(width: 190, height: 120)
                    Text("\(t.ids.count) Tracks").font(.headline).foregroundStyle(.primary)
                    Text("Type in a field to set it for all of them.").font(.caption).foregroundStyle(.secondary)
                    HStack { Text("Shared Details"); Spacer() }.padding(.top, 14)
                }
                .frame(maxWidth: .infinity)
            }
            Section {
                Toggle("Leave Out When Applying", isOn: Binding(get: { t.skipped == t.ids.count }, set: { v in
                    send("inspector", ["op": "bulkSkip", "ids": t.ids, "value": v])
                }))
            } footer: {
                if t.skipped > 0 && t.skipped < t.ids.count {
                    Text("\(t.skipped) of them are left out now.").font(.callout).foregroundStyle(.secondary)
                }
            }
        }
        .formStyle(.grouped)
    }
}

/// The 3-band waveform as the CDJ-3000 draws it: bass in blue, mids in amber, highs in
/// white, mirrored around the middle, on a dark panel. A click plays from there.
private struct ThreeBandWave: View {
    let columns: [UInt8]
    let seek: (Double) -> Void
    private static let colours: [Color] = [
        Color(red: 0x2A / 255, green: 0x64 / 255, blue: 0xE0 / 255),
        Color(red: 0xF0 / 255, green: 0xA5 / 255, blue: 0x2A / 255),
        Color(red: 0xF4 / 255, green: 0xF6 / 255, blue: 0xF8 / 255),
    ]
    private static let scale: [CGFloat] = [1, 0.85, 0.6]

    var body: some View {
        GeometryReader { g in
            Canvas { ctx, size in
                let n = columns.count / 3
                guard n > 0 else { return }
                let mid = size.height / 2
                let step = max(1, size.width / CGFloat(n))
                for band in 0..<3 {
                    var path = Path()
                    for i in 0..<n {
                        let v = CGFloat(columns[i * 3 + band]) / 255 * mid * Self.scale[band]
                        guard v >= 0.5 else { continue }
                        path.addRect(CGRect(x: CGFloat(i) * size.width / CGFloat(n), y: mid - v, width: step, height: v * 2))
                    }
                    ctx.fill(path, with: .color(Self.colours[band]))
                }
            }
            .background(Color(red: 0x10 / 255, green: 0x14 / 255, blue: 0x18 / 255))
            .clipShape(RoundedRectangle(cornerRadius: 4, style: .continuous))
            .contentShape(Rectangle())
            .onTapGesture(coordinateSpace: .local) { p in seek(max(0, min(1, p.x / max(1, g.size.width)))) }
        }
        .accessibilityElement()
        .accessibilityLabel("Waveform")
        .accessibilityHint("Click to play from there")
    }
}

/// Hot cues A–H as the players show them: eight pads, and where each sits in the track.
private struct HotCuePads: View {
    @ObservedObject var m: InspectorModel
    let t: IOne
    private static let letters = Array("ABCDEFGH").map(String.init)
    private var loaded: Bool { t.cueLoaded ?? false }

    var body: some View {
        let cues = Dictionary(uniqueKeysWithValues: (t.cues ?? []).map { ($0.slot, $0) })
        VStack(spacing: 10) {
            if let w = t.wave, let data = Data(base64Encoded: w), !data.isEmpty {
                ThreeBandWave(columns: [UInt8](data)) { at in m.op("seek", ["value": at]) }
                    .frame(height: 56)
            }
            if let d = t.durationMs, d > 0, !(t.cues ?? []).isEmpty {
                GeometryReader { g in
                    ZStack(alignment: .leading) {
                        Capsule().fill(.quaternary).frame(height: 4)
                        ForEach(t.cues ?? [], id: \.slot) { c in
                            Text(c.letter)
                                .font(.system(size: 9, weight: .bold))
                                .foregroundStyle(Self.ink(c.slot))
                                .frame(width: 14, height: 14)
                                .background(Self.colour(c.slot), in: RoundedRectangle(cornerRadius: 3, style: .continuous))
                                .offset(x: max(0, min(g.size.width - 14, g.size.width * CGFloat((c.ms ?? 0) / d) - 7)))
                        }
                    }
                    .frame(height: 14)
                }
                .frame(height: 14)
                .accessibilityHidden(true)
            }
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 6), count: 4), spacing: 6) {
                ForEach(1...8, id: \.self) { slot in
                    pad(slot, cues[slot])
                }
            }
        }
        .padding(.vertical, 4)
    }

    /// Hot cues A–H each in their own colour, as on the players' pads (the same as the export writes).
    static let colours: [UInt32] = [0xEA2C2C, 0xF8821A, 0xF1E315, 0x30D25A, 0x1FA3F5, 0x5A4FF5, 0xC147EB, 0xF54FA6]
    static func colour(_ slot: Int) -> Color {
        let v = colours[(max(1, slot) - 1) % 8]
        return Color(red: Double(v >> 16 & 0xFF) / 255, green: Double(v >> 8 & 0xFF) / 255, blue: Double(v & 0xFF) / 255)
    }
    /// Dark letters on the yellow pad, which white can't be read on.
    static func ink(_ slot: Int) -> Color { slot == 3 ? Color(white: 0.11) : .white }

    @ViewBuilder private func pad(_ slot: Int, _ c: ICue?) -> some View {
        let letter = Self.letters[slot - 1]
        Button {
            if c != nil { m.op("jumpCue", ["slot": slot]) } else { m.op("setCue", ["slot": slot]) }
        } label: {
            VStack(alignment: .leading, spacing: 1) {
                Text(letter).font(.caption.weight(.bold))
                Text(c?.time ?? "–").font(.caption2).monospacedDigit().lineLimit(1)
            }
            .frame(maxWidth: .infinity, minHeight: 34, alignment: .leading)
            .padding(.horizontal, 7)
            .foregroundStyle(c != nil ? Self.ink(slot) : Color.secondary)
            .background(
                RoundedRectangle(cornerRadius: 7, style: .continuous)
                    .fill(c != nil ? AnyShapeStyle(Self.colour(slot).gradient) : AnyShapeStyle(.quaternary))
            )
            .contentShape(RoundedRectangle(cornerRadius: 7, style: .continuous))
        }
        .buttonStyle(.plain)
        .disabled(c == nil && !loaded)
        .opacity(c == nil && !loaded ? 0.55 : 1)
        .help(c.map { "Hot cue \(letter) at \($0.time)\($0.comment.isEmpty ? "" : " · \($0.comment)"). Click to play from here." } ?? (loaded ? "Set hot cue \(letter) here" : "Play the track to set hot cue \(letter)"))
        .contextMenu {
            if c != nil {
                Button("Play from Here") { m.op("jumpCue", ["slot": slot]) }
                Button("Set Here Instead") { m.op("setCue", ["slot": slot]) }.disabled(!loaded)
                Divider()
                Button("Remove Hot Cue \(letter)") { m.op("clearCue", ["slot": slot]) }
            } else {
                Button("Set Hot Cue \(letter) Here") { m.op("setCue", ["slot": slot]) }.disabled(!loaded)
            }
        }
        .accessibilityLabel(c.map { "Hot cue \(letter), \($0.time)" } ?? "Hot cue \(letter), not set")
    }
}


/// A plain icon button that lights up under the pointer and darkens when pressed,
/// for buttons drawn on glass (the glass itself has no hover of its own here).
private struct Hovered<S: Shape>: ButtonStyle {
    let shape: S
    func makeBody(configuration: Configuration) -> some View {
        Highlight(configuration: configuration, shape: shape)
    }
    final class Hover: ObservableObject { @Published var on = false }
    struct Highlight: View {
        let configuration: Configuration
        let shape: S
        @StateObject private var h = Hover()
        var body: some View {
            configuration.label
                .foregroundStyle(.primary)
                .background(shape.fill(Color.primary.opacity(configuration.isPressed ? 0.18 : h.on ? 0.1 : 0)))
                .onHover { h.on = $0 }
                .animation(.easeOut(duration: 0.12), value: h.on)
        }
    }
}


/// How loud a track is against the rest of the stick, so the gain needs no guessing.
/// The track's quality at a glance: a grade, where its format sits, how far the highs
/// reach, a checklist, then the advice for anything found.
private struct QualityCard: View {
    let q: IQuality
    let busy: Bool
    let check: () -> Void
    private static let tiers = ["Lower", "256", "320", "Lossless"]
    private static let tierColors: [Color] = [.red, .orange, .blue, .green]
    private func color(_ tone: String) -> Color { tone == "green" ? .green : tone == "red" ? .red : .orange }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 10) {
                Image(systemName: q.tone == "green" ? "checkmark.seal.fill" : "exclamationmark.triangle.fill")
                    .font(.system(size: 34))
                    .symbolRenderingMode(.palette)
                    .foregroundStyle(.white, color(q.tone))
                    .frame(width: 44, height: 44)
                VStack(alignment: .leading, spacing: 1) {
                    Text(q.grade).font(.headline)
                    Text(q.format).font(.caption).foregroundStyle(.secondary).monospacedDigit()
                }
                Spacer(minLength: 0)
            }
            HStack(spacing: 3) {
                ForEach(0..<4, id: \.self) { i in
                    Text(Self.tiers[i])
                        .font(.caption2.weight(i == q.tier ? .semibold : .regular))
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 3)
                        .foregroundStyle(i == q.tier ? AnyShapeStyle(.white) : i < q.tier ? AnyShapeStyle(.secondary) : AnyShapeStyle(.tertiary))
                        .background(i == q.tier ? AnyShapeStyle(Self.tierColors[i]) : AnyShapeStyle(.quaternary.opacity(0.6)), in: RoundedRectangle(cornerRadius: 5, style: .continuous))
                }
            }
            .accessibilityElement()
            .accessibilityLabel("Sound quality")
            .accessibilityValue(Self.tiers[max(0, min(3, q.tier))])
            if let r = q.range {
                VStack(alignment: .leading, spacing: 4) {
                    GeometryReader { g in
                        ZStack(alignment: .leading) {
                            Capsule().fill(.quaternary)
                            Capsule().fill(color(r.tone)).frame(width: g.size.width * r.fraction)
                        }
                    }
                    .frame(height: 6)
                    Text(r.text).font(.caption).foregroundStyle(.secondary)
                }
            }
            LazyVGrid(columns: [GridItem(.flexible(), alignment: .leading), GridItem(.flexible(), alignment: .leading)], alignment: .leading, spacing: 6) {
                ForEach(q.checks, id: \.label) { c in
                    Label {
                        Text(c.label).lineLimit(1).foregroundStyle(c.state == "unknown" ? .tertiary : .primary)
                    } icon: {
                        switch c.state {
                        case "ok": Image(systemName: "checkmark.circle.fill").foregroundStyle(.green)
                        case "bad": Image(systemName: "xmark.circle.fill").foregroundStyle(.red)
                        case "warn": Image(systemName: "exclamationmark.circle.fill").foregroundStyle(.orange)
                        default: Image(systemName: "questionmark.circle").foregroundStyle(.tertiary)
                        }
                    }
                    .font(.caption)
                }
            }
            ForEach(q.advice, id: \.text) { a in
                Text(a.text)
                    .font(.callout)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(8)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background((a.serious ? Color.red : Color.orange).opacity(0.14), in: RoundedRectangle(cornerRadius: 8, style: .continuous))
            }
            if !q.checked {
                Button("Check Audio", action: check).disabled(busy)
            }
        }
        .padding(.vertical, 4)
    }
}

private struct LoudnessMeter: View {
    let l: ILoudness
    private let lo = -20.0, hi = -4.0
    private func at(_ v: Double) -> Double { min(1, max(0, (v - lo) / (hi - lo))) }
    var advice: String {
        guard let m = l.median else { return "" }
        let o = (l.lufs - m).rounded(toPlaces: 1)
        if abs(o) < 1.5 { return "As loud as most of this stick." }
        return o > 0
            ? String(format: "%.1f dB louder than most of this stick: turn the gain down a little.", o)
            : String(format: "%.1f dB quieter than most of this stick: turn the gain up a little.", -o)
    }
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline) {
                Text(String(format: "%.1f", l.lufs)).font(.title3.weight(.semibold)).monospacedDigit()
                + Text(" LUFS").font(.caption).foregroundColor(.secondary)
                Spacer()
                if let p = l.peak {
                    Text(String(format: "Peak %.1f dBFS", p > -0.05 ? 0 : p)).font(.caption).foregroundStyle(.secondary).monospacedDigit()
                }
            }
            GeometryReader { g in
                ZStack(alignment: .leading) {
                    Capsule().fill(.quaternary)
                    Capsule()
                        .fill(LinearGradient(colors: [.green, .accentColor, .orange], startPoint: .leading, endPoint: .trailing))
                        .frame(width: g.size.width * at(l.lufs))
                    if let m = l.median {
                        Capsule().fill(.primary).frame(width: 2, height: 12)
                            .offset(x: g.size.width * at(m) - 1)
                            .help(String(format: "Most of this stick: %.1f LUFS", m))
                    }
                }
            }
            .frame(height: 12)
            .accessibilityElement()
            .accessibilityLabel("Loudness")
            .accessibilityValue(String(format: "%.1f LUFS", l.lufs))
            if !advice.isEmpty {
                Text(advice).font(.caption).foregroundStyle(.secondary)
            }
        }
        .padding(.vertical, 2)
    }
}

private extension Double {
    func rounded(toPlaces p: Int) -> Double {
        let f = pow(10, Double(p))
        return (self * f).rounded() / f
    }
}

/// For the probe: the Quality card for a thin MP3 (checked) and an unchecked one, in a window.
public func probeQuality() -> Int {
    let thin = IQuality(grade: "Thin", tone: "red", format: "MP3 · 128 kbps · 44.1 kHz", tier: 0, range: IQRange(fraction: 0.73, text: "Highs stop at 16 kHz", tone: "red"),
                        checks: [IQCheck(label: "Bitrate", state: "bad"), IQCheck(label: "Frequency range", state: "bad"), IQCheck(label: "No clipping", state: "ok"), IQCheck(label: "Stereo", state: "ok"), IQCheck(label: "No long silence", state: "ok"), IQCheck(label: "Plays on every CDJ", state: "ok")],
                        advice: [IQAdvice(text: "128 kbps: below 256, the highs get thin on a big system. Look for a 320 kbps or lossless copy.", serious: true)], checked: true)
    let fresh = IQuality(grade: "Not checked yet", tone: "orange", format: "MP3 · 320 kbps · 44.1 kHz", tier: 2, range: nil,
                         checks: [IQCheck(label: "Bitrate", state: "ok"), IQCheck(label: "Frequency range", state: "unknown"), IQCheck(label: "No clipping", state: "unknown"), IQCheck(label: "Stereo", state: "unknown"), IQCheck(label: "No long silence", state: "unknown"), IQCheck(label: "Plays on every CDJ", state: "ok")],
                         advice: [], checked: false)
    let v = Form {
        Section("Quality") { QualityCard(q: thin, busy: false) {} }
        Section("Quality") { QualityCard(q: fresh, busy: false) {} }
    }.formStyle(.grouped).frame(width: 320, height: 620)
    let w = NSWindow(contentViewController: NSHostingController(rootView: v))
    w.center()
    w.makeKeyAndOrderFront(nil)
    return w.windowNumber
}
