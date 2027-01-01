// File → Import on macOS: a real sheet on the main window, so it gets Liquid Glass, the system
// segmented control, text field, buttons and open panel. The web view does the importing and
// sends what to show; the sheet sends back what was asked for ("import" events).
import AppKit
import SwiftUI
import UniformTypeIdentifiers

struct IFoundLibrary: Codable, Hashable { let app, name, path, short: String }
struct IKeyValue: Codable, Hashable { let label, value: String }
struct IImportResult: Codable, Hashable {
    let title: String
    let line: String
    let rows: [IKeyValue]
    let missing: [String]?
}
struct IImportState: Codable {
    var open = false
    /// What is running: "link", or the path of the library being read.
    var busy: String?
    var error: String?
    /// Libraries found in their usual places; nil while still looking.
    var found: [IFoundLibrary]?
    var result: IImportResult?
}

final class ImportModel: ObservableObject {
    @Published var s = IImportState()
    @Published var tab = 0
    @Published var text = ""
}

final class ImportController {
    static let shared = ImportController()
    let model = ImportModel()
    private var sheet: NSWindow?

    func update(_ data: Data) {
        guard let s = try? JSONDecoder().decode(IImportState.self, from: data) else { return }
        model.s = s
        s.open ? show() : dismiss()
    }

    private func show() {
        guard sheet == nil, let main = MainToolbar.shared.window else { return }
        model.tab = 0
        model.text = ""
        let host = NSHostingController(rootView: AccentTinted(content: ImportView(m: model)))
        let w = NSWindow(contentViewController: host)
        w.styleMask = [.titled, .fullSizeContentView]
        w.titlebarAppearsTransparent = true
        w.titleVisibility = .hidden
        sheet = w
        main.beginSheet(w)
    }

    private func dismiss() {
        guard let w = sheet else { return }
        w.sheetParent?.endSheet(w)
        sheet = nil
    }

    /// The open panel, as a sheet on this sheet.
    func choose(folder: Bool) {
        guard let w = sheet else { return }
        let p = NSOpenPanel()
        p.canChooseDirectories = folder
        p.canChooseFiles = !folder
        p.allowsMultipleSelection = false
        p.prompt = "Import"
        if folder {
            p.message = "Choose a _Serato_ folder, or the drive that holds one."
        } else {
            p.message = "Choose a rekordbox XML file or a Traktor collection.nml."
            p.allowedContentTypes = [.xml] + [UTType(filenameExtension: "nml")].compactMap { $0 }
        }
        p.beginSheetModal(for: w) { r in
            if r == .OK, let u = p.url { send("import", ["op": "library", "path": u.path]) }
        }
    }
}

private struct ImportView: View {
    @ObservedObject var m: ImportModel
    private var busy: Bool { m.s.busy != nil }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text("Import")
                .font(.headline)
                .frame(maxWidth: .infinity)
            if let r = m.s.result {
                result(r)
            } else {
                Picker("Import from", selection: $m.tab) {
                    Text("Playlist").tag(0)
                    Text("DJ App").tag(1)
                }
                .pickerStyle(.segmented)
                .labelsHidden()
                .fixedSize()
                .frame(maxWidth: .infinity)
                if m.tab == 0 { playlist } else { djApp }
            }
            if let e = m.s.error {
                Label(e, systemImage: "exclamationmark.triangle.fill")
                    .foregroundStyle(.red)
                    .fixedSize(horizontal: false, vertical: true)
            }
            footer
        }
        .padding(20)
        .frame(width: 520)
    }

    private func note(_ s: String) -> some View {
        Text(s)
            .font(.callout)
            .foregroundStyle(.secondary)
            .fixedSize(horizontal: false, vertical: true)
    }

    private func working(_ s: String) -> some View {
        HStack(spacing: 8) {
            ProgressView().controlSize(.small)
            Text(s).foregroundStyle(.secondary)
        }
    }

    @ViewBuilder private var playlist: some View {
        VStack(alignment: .leading, spacing: 8) {
            note("Paste a Spotify, Deezer or SoundCloud playlist link, or a SoundCloud track link. Tracks are matched to your files, which then get the playlist’s titles, artists and covers to review. Public SoundCloud sets need no account or app.")
            note("For a tracklist from anywhere, select the track list on the page, copy it and paste it here. Deckprep finds the files and makes the playlist; their tags stay as they are.")
        }
        // verbatim: a plain grey placeholder, not a link.
        TextField(text: $m.text, prompt: Text(verbatim: "https://open.spotify.com/playlist/… or a pasted tracklist"), axis: .vertical) {
            Text("Playlist link or tracklist")
        }
            .lineLimit(1...8)
            .textFieldStyle(.roundedBorder)
            .disabled(busy)
            .onSubmit(submit)
        if busy { working(m.text.contains("\n") ? "Matching tracks…" : "Reading the playlist and matching tracks…") }
    }

    @ViewBuilder private var djApp: some View {
        note("Brings tags, hot cues, ratings and playlists from rekordbox, Traktor or Serato into the open tracks. Only what a track is missing is filled in, five stars become a favourite, and everything shows up for review before Apply.")
        if let found = m.s.found {
            if found.isEmpty {
                note("No libraries found in their usual places. Choose one below.")
            } else {
                GroupBox {
                    VStack(spacing: 0) {
                        ForEach(Array(found.enumerated()), id: \.element) { i, f in
                            if i > 0 { Divider() }
                            HStack(spacing: 10) {
                                Image(systemName: f.app == "serato" ? "folder" : "doc")
                                    .foregroundStyle(.tint)
                                    .frame(width: 20)
                                VStack(alignment: .leading, spacing: 1) {
                                    Text(f.name).fontWeight(.semibold)
                                    Text(f.short)
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                        .lineLimit(1)
                                        .truncationMode(.middle)
                                        .help(f.path)
                                }
                                Spacer()
                                if m.s.busy == f.path {
                                    ProgressView().controlSize(.small)
                                } else {
                                    Button("Import") { send("import", ["op": "library", "path": f.path]) }
                                        .disabled(busy)
                                }
                            }
                            .padding(.vertical, 6)
                            .padding(.horizontal, 4)
                        }
                    }
                }
            }
        } else {
            working("Looking for libraries…")
        }
        note("rekordbox keeps its own library locked: in rekordbox, choose File → Export Collection in xml format, then choose that file here.")
        if let b = m.s.busy, b != "link", !(m.s.found ?? []).contains(where: { $0.path == b }) {
            working("Reading the library and matching tracks…")
        }
    }

    private func result(_ r: IImportResult) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            (Text(r.title).fontWeight(.semibold) + Text(r.line))
                .fixedSize(horizontal: false, vertical: true)
            if !r.rows.isEmpty { GroupBox {
                VStack(spacing: 0) {
                    ForEach(Array(r.rows.enumerated()), id: \.element) { i, row in
                        if i > 0 { Divider() }
                        HStack {
                            Text(row.label)
                            Spacer()
                            Text(row.value).foregroundStyle(.secondary).monospacedDigit()
                        }
                        .padding(.vertical, 5)
                        .padding(.horizontal, 4)
                    }
                }
            } }
            if let missing = r.missing, !missing.isEmpty {
                note("Not found among your files:")
                ScrollView {
                    VStack(alignment: .leading, spacing: 3) {
                        ForEach(missing, id: \.self) { Text($0) }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .frame(maxHeight: 140)
            }
        }
    }

    private var footer: some View {
        HStack(spacing: 10) {
            if m.s.result != nil {
                Spacer()
                Button("Done", action: close).keyboardShortcut(.defaultAction).sheetButton(prominent: true)
            } else if m.tab == 0 {
                Spacer()
                Button("Cancel", action: close).keyboardShortcut(.cancelAction).sheetButton()
                Button("Import", action: submit)
                    .keyboardShortcut(.defaultAction)
                    .disabled(m.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || busy)
                    .sheetButton(prominent: true)
            } else {
                Button("Choose Serato Folder…") { ImportController.shared.choose(folder: true) }.disabled(busy).sheetButton()
                Button("Choose File…") { ImportController.shared.choose(folder: false) }.disabled(busy).sheetButton()
                Spacer()
                Button("Cancel", action: close).keyboardShortcut(.cancelAction).sheetButton()
            }
        }
        .controlSize(.large)
        .padding(.top, 4)
    }

    private func submit() {
        let t = m.text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !t.isEmpty, !busy else { return }
        send("import", ["op": "link", "text": t])
    }

    private func close() { send("import", ["op": "close"]) }
}

private extension View {
    /// Liquid Glass capsules on macOS 26 and later; the bordered styles before.
    @ViewBuilder func sheetButton(prominent: Bool = false) -> some View {
        if #available(macOS 26, *) {
            if prominent { buttonStyle(.glassProminent).buttonBorderShape(.capsule) } else { buttonStyle(.glass).buttonBorderShape(.capsule) }
        } else {
            if prominent { buttonStyle(.borderedProminent) } else { buttonStyle(.bordered) }
        }
    }
}
