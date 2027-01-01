// Apply on macOS: a real sheet on the main window, so it gets Liquid Glass and Apple's own
// progress, buttons and list styles. The web view works out what to show (applyView.ts)
// and sends it on every change; the sheet sends back "apply" events (apply, close, reveal).
import AppKit
import SwiftUI

struct ATile: Codable, Hashable { let symbol, value, label: String; var tone: String? }
struct AStep: Codable, Hashable { let label, state: String }
struct ANotice: Codable, Hashable { let tone, text: String }
struct AItem: Codable, Hashable { let id, text: String }
struct AWhere: Codable, Hashable { let verb, name, path: String }
struct ARun: Codable, Hashable { let fraction: Double; let percent, stage, detail, eta: String; let steps: [AStep] }
struct AReport: Codable, Hashable { let ok: Bool; let line: String; let errors, notes: [AItem] }
struct AState: Codable {
    var open = false
    var phase: String?
    var title: String?
    var `where`: AWhere?
    var tiles: [ATile]?
    var notices: [ANotice]?
    var error: String?
    var run: ARun?
    var report: AReport?
    var revealLabel: String?
}

final class ApplyModel: ObservableObject {
    @Published var s = AState()
}

final class ApplyController {
    static let shared = ApplyController()
    let model = ApplyModel()
    private var sheet: NSWindow?

    func update(_ data: Data) {
        guard let s = try? JSONDecoder().decode(AState.self, from: data) else { return }
        withAnimation(.smooth(duration: 0.35)) { model.s = s }
        s.open ? show() : dismiss()
    }

    private func show() {
        guard sheet == nil, let main = MainToolbar.shared.window else { return }
        let host = NSHostingController(rootView: AccentTinted(content: ApplyView(m: model)))
        host.sizingOptions = [.preferredContentSize]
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
}

private extension View {
    @ViewBuilder func glassButton(prominent: Bool = false) -> some View {
        if #available(macOS 26, *) {
            if prominent { buttonStyle(.glassProminent).buttonBorderShape(.capsule) } else { buttonStyle(.glass).buttonBorderShape(.capsule) }
        } else {
            if prominent { buttonStyle(.borderedProminent) } else { buttonStyle(.bordered) }
        }
    }
}

private func tone(_ t: String?) -> Color {
    switch t {
    case "red": .red
    case "orange": .orange
    case "green": .green
    default: .accentColor
    }
}

private struct ApplyView: View {
    @ObservedObject var m: ApplyModel
    private var s: AState { m.s }
    private var running: Bool { s.phase == "running" }
    private var done: Bool { s.phase == "done" }

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            if done, let r = s.report {
                Image(systemName: r.ok ? "checkmark.circle.fill" : "exclamationmark.triangle.fill")
                    .font(.system(size: 52))
                    .symbolRenderingMode(.palette)
                    .foregroundStyle(.white, r.ok ? Color.green : Color.orange)
                    .frame(maxWidth: .infinity)
                    .transition(.scale.combined(with: .opacity))
            }
            Text(s.title ?? "Apply Changes")
                .font(.title2.weight(.semibold))
                .frame(maxWidth: .infinity)
            if let w = s.where { whereRow(w) }
            if let run = s.run {
                progress(run)
            } else if let tiles = s.tiles, !tiles.isEmpty {
                tileGrid(tiles)
            }
            if s.run == nil {
                ForEach(s.notices ?? [], id: \.text) { n in
                    Label {
                        Text(n.text).fixedSize(horizontal: false, vertical: true)
                    } icon: {
                        Image(systemName: n.tone == "orange" ? "exclamationmark.triangle.fill" : "info.circle.fill")
                            .foregroundStyle(n.tone == "orange" ? .orange : .secondary)
                    }
                    .font(.callout)
                }
            }
            if let e = s.error {
                Label(e, systemImage: "xmark.octagon.fill")
                    .foregroundStyle(.red)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if let r = s.report { reportLists(r) }
            footer
        }
        .padding(24)
        .frame(width: 540)
    }

    private func whereRow(_ w: AWhere) -> some View {
        HStack(spacing: 12) {
            Image(systemName: "externaldrive.fill")
                .font(.title2)
                .foregroundStyle(.tint)
                .frame(width: 40, height: 40)
                .background(.tint.opacity(0.15), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            VStack(alignment: .leading, spacing: 1) {
                Text(w.verb).font(.caption).foregroundStyle(.secondary)
                Text(w.name).font(.headline)
                Text(w.path).font(.caption).foregroundStyle(.secondary).lineLimit(1).truncationMode(.head).help(w.path)
            }
            Spacer(minLength: 0)
        }
        .padding(12)
        .background(.quaternary.opacity(0.5), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
    }

    private func tileGrid(_ tiles: [ATile]) -> some View {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 150), spacing: 10)], spacing: 10) {
            ForEach(tiles, id: \.label) { t in
                VStack(alignment: .leading, spacing: 2) {
                    HStack(spacing: 6) {
                        Image(systemName: t.symbol).foregroundStyle(tone(t.tone))
                        Text(t.value).font(.title2.weight(.semibold)).monospacedDigit().contentTransition(.numericText())
                    }
                    Text(t.label).font(.caption).foregroundStyle(.secondary).lineLimit(2)
                }
                .frame(maxWidth: .infinity, minHeight: 56, alignment: .leading)
                .padding(10)
                .background(.quaternary.opacity(0.35), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
            }
        }
    }

    private func progress(_ run: ARun) -> some View {
        HStack(alignment: .top, spacing: 22) {
            ZStack {
                Circle().stroke(.quaternary, lineWidth: 7)
                Circle()
                    .trim(from: 0, to: run.fraction)
                    .stroke(.tint, style: StrokeStyle(lineWidth: 7, lineCap: .round))
                    .rotationEffect(.degrees(-90))
                Text(run.percent)
                    .font(.title3.weight(.semibold))
                    .monospacedDigit()
                    .contentTransition(.numericText())
            }
            .frame(width: 96, height: 96)
            .accessibilityElement()
            .accessibilityLabel("\(run.stage), \(run.percent)")
            VStack(alignment: .leading, spacing: 4) {
                Text(run.stage).font(.headline)
                Text(run.detail.isEmpty ? " " : run.detail).font(.callout).foregroundStyle(.secondary).lineLimit(1).truncationMode(.middle)
                Text(run.eta.isEmpty ? " " : run.eta).font(.callout).foregroundStyle(.secondary)
                VStack(alignment: .leading, spacing: 7) {
                    ForEach(run.steps, id: \.label) { st in
                        HStack(spacing: 8) {
                            Group {
                                switch st.state {
                                case "done": Image(systemName: "checkmark.circle.fill").foregroundStyle(.green)
                                case "now": ProgressView().controlSize(.small)
                                default: Image(systemName: "circle").foregroundStyle(.tertiary)
                                }
                            }
                            .frame(width: 16, height: 16)
                            Text(st.label).foregroundStyle(st.state == "next" ? .tertiary : st.state == "done" ? .secondary : .primary)
                        }
                    }
                }
                .padding(.top, 8)
            }
            Spacer(minLength: 0)
        }
        .padding(.vertical, 4)
    }

    @ViewBuilder private func reportLists(_ r: AReport) -> some View {
        if !r.errors.isEmpty {
            DisclosureGroup(r.errors.count == 1 ? "1 file wasn’t changed" : "\(r.errors.count) files weren’t changed") { itemList(r.errors) }
        }
        if !r.notes.isEmpty {
            DisclosureGroup(r.notes.count == 1 ? "1 file with a step left out" : "\(r.notes.count) files with a step left out") { itemList(r.notes) }
        }
        ForEach(s.notices ?? [], id: \.text) { n in Text(n.text).font(.callout).foregroundStyle(.secondary) }
        Text(r.line).font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
    }

    private func itemList(_ items: [AItem]) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 6) {
                ForEach(items, id: \.self) { i in
                    (Text(i.id).bold() + Text(": \(i.text)")).font(.callout).textSelection(.enabled)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .frame(maxHeight: 160)
    }

    private var footer: some View {
        HStack(spacing: 10) {
            Spacer()
            if done {
                Button(s.revealLabel ?? "Show in Finder") { send("apply", ["op": "reveal"]) }.glassButton()
                Button("Done") { send("apply", ["op": "close"]) }
                    .glassButton(prominent: true)
                    .keyboardShortcut(.return, modifiers: [])
            } else {
                Button("Cancel") { send("apply", ["op": "close"]) }
                    .glassButton()
                    .keyboardShortcut(.cancelAction)
                    .disabled(running)
                Button(running ? "Applying…" : "Apply") { send("apply", ["op": "apply"]) }
                    .glassButton(prominent: true)
                    .keyboardShortcut(.return, modifiers: [])
                    .disabled(running)
            }
        }
        .controlSize(.large)
    }
}

/// For the probe: the sheet's three phases in a window, to look at.
public func probeApply(_ phase: String) -> Int {
    let json: String
    switch phase {
    case "running":
        json = #"{"open":true,"phase":"running","title":"Applying Changes","where":{"verb":"Writes to","name":"WLB02-A","path":"/Volumes/WLB02-A"},"tiles":[],"notices":[],"run":{"fraction":0.42,"percent":"42%","stage":"Preparing tracks","detail":"21 of 50 tracks · Left Back - SHUFFA.mp3","eta":"About 2 minutes left","steps":[{"label":"Prepare the tracks","state":"now"},{"label":"Write the Pioneer library","state":"next"},{"label":"Finish up","state":"next"}]}}"#
    case "done":
        json = #"{"open":true,"phase":"done","title":"All Set","where":{"verb":"Written to","name":"WLB02-A","path":"/Volumes/WLB02-A"},"tiles":[{"symbol":"music.note","value":"293","label":"tracks in the library"},{"symbol":"music.note.list","value":"12","label":"playlists"},{"symbol":"waveform","value":"47","label":"analysed"}],"notices":[],"report":{"ok":true,"line":"Eject the stick before you unplug it.","errors":[],"notes":[]},"revealLabel":"Show in Finder"}"#
    default:
        json = #"{"open":true,"phase":"review","title":"Apply Changes","where":{"verb":"Writes to","name":"WLB02-A","path":"/Volumes/WLB02-A"},"tiles":[{"symbol":"waveform","value":"47","label":"get waveforms, beat grids and BPM"},{"symbol":"pencil","value":"3","label":"get new details"},{"symbol":"photo","value":"2","label":"new covers"}],"notices":[{"tone":"neutral","text":"Tracks rekordbox already analysed keep their cue points and waveforms. The current library is backed up first."}]}"#
    }
    let m = ApplyModel()
    m.s = (try? JSONDecoder().decode(AState.self, from: Data(json.utf8))) ?? AState()
    let host = NSHostingController(rootView: ApplyView(m: m))
    let w = NSWindow(contentViewController: host)
    w.styleMask = [.titled, .fullSizeContentView]
    w.titlebarAppearsTransparent = true
    w.titleVisibility = .hidden
    w.center()
    w.makeKeyAndOrderFront(nil)
    return w.windowNumber
}
