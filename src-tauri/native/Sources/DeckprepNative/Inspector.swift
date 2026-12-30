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
    private var host: NSHostingView<InspectorRoot>?

    func update(_ data: Data) {
        guard let v = try? JSONDecoder().decode(IView.self, from: data) else { return }
        guard v.visible, let f = v.frame, let cv = MainToolbar.shared.window?.contentView else {
            host?.isHidden = true
            return
        }
        if host == nil {
            let h = NSHostingView(rootView: InspectorRoot(m: model))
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
                Button { m.op("play") } label: { Label("Play", systemImage: "play.fill") }
                Button { m.op("chooseArt") } label: { Label("Choose Cover", systemImage: "photo") }
                if t.art != nil {
                    Button { m.op("clearArt") } label: {
                        Label(t.artNew ? "Undo New Cover" : "Remove Cover", systemImage: t.artNew ? "arrow.uturn.backward" : "trash")
                    }
                }
            }
            .labelStyle(.iconOnly)
            .font(.system(size: 13, weight: .medium))
            .controlSize(.large)
            .inspectorGlass()
            .padding(.top, 4)
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 8)
        .padding(.bottom, 6)
    }
}

private extension View {
    @ViewBuilder func inspectorGlass() -> some View {
        if #available(macOS 26, *) {
            self.buttonStyle(.glass).buttonBorderShape(.circle)
        } else {
            self.buttonStyle(.bordered)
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
            Section("Album") {
                field("album", "Album")
                field("albumArtist", "Album Artist")
                field("trackNumber", "Track")
                field("discNumber", "Disc")
                field("year", "Year")
            }
            Section("Sound") {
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
            }
            Section("More") {
                field("comment", "Comment")
                field("isrc", "ISRC")
            }
            if !t.candidates.isEmpty {
                Section("Matches") {
                    ForEach(t.candidates, id: \.index) { c in
                        CandidateRow(c: c, busy: busy) { withArt in m.op("candidate", ["index": c.index, "withArt": withArt]) }
                    }
                }
            }
            if !t.analysis.isEmpty {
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
            Section {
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
            }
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
