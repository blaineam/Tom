import SwiftUI
import TomKit

/// One place for every way to take a song out of Tom. The basics are free; the rest are the optional Plus extras.
struct ExportSheet: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    let rendered: RenderedSong
    /// The editable blueprint, when the song has one (stems need it).
    let blueprint: Blueprint?
    @State private var exactMinutes = 1
    @State private var exactSeconds = 0
    @State private var working: String?
    @State private var ready: [Ready] = []
    @State private var error: String?

    struct Ready: Identifiable { let id = UUID(); let label: String; let urls: [URL] }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 16) {
                    Card(title: "Free") {
                        ShareLink(item: model.shareURL(rendered.song), subject: Text(rendered.song.title)) { row("Share a link", "Anyone can open it in Tom or on the web.", "link") }
                        if let wav = model.export(rendered, midi: false) { ShareLink(item: wav) { row("Audio file (WAV)", "CD quality, \(clock(rendered.seconds)).", "waveform") } }
                        if let mid = model.export(rendered, midi: true) { ShareLink(item: mid) { row("MIDI file", "One track per part, for Logic, GarageBand and others.", "pianokeys") } }
                    }
                    Card(title: "Tom Plus (optional)") {
                        VStack(alignment: .leading, spacing: 8) {
                            Label(PlusFeature.exactLength.title, systemImage: PlusFeature.exactLength.symbol).font(.headline)
                            Text(PlusFeature.exactLength.detail).font(.footnote).foregroundStyle(Theme.muted)
                            HStack {
                                Stepper("\(exactMinutes) min", value: $exactMinutes, in: 0...30)
                                Stepper("\(exactSeconds) sec", value: $exactSeconds, in: 0...59, step: 5)
                            }.font(.subheadline.monospacedDigit())
                            Button("Make it \(exactMinutes):\(String(format: "%02d", exactSeconds))") { run(.exactLength, "Exact length") { try await exact() } }.buttonStyle(SoftButtonStyle()).disabled(working != nil)
                        }
                        Divider().overlay(Theme.edge)
                        action(.loop, "Make a seamless loop") { try await loop() }
                        Divider().overlay(Theme.edge)
                        action(.studioWav, "Make a 24-bit WAV") { try await studio() }
                        Divider().overlay(Theme.edge)
                        action(.stems, "Make stems") { try await stems() }
                    }
                    if let w = working { HStack(spacing: 10) { ProgressView(); Text("Preparing \(w)…").foregroundStyle(Theme.muted) } }
                    ForEach(ready) { r in
                        Card { ShareLink(items: r.urls) { row(r.label, r.urls.count == 1 ? r.urls[0].lastPathComponent : "\(r.urls.count) files ready to share", "square.and.arrow.up") } }
                    }
                    if let e = error { Label(e, systemImage: "exclamationmark.triangle.fill").font(.footnote).foregroundStyle(Theme.danger) }
                    Button("Learn about Tom Plus") { later(nil) }.buttonStyle(.plain).font(.footnote).foregroundStyle(Theme.muted)
                }
                .padding(20).frame(maxWidth: 560).frame(maxWidth: .infinity)
            }
            .background(Theme.body).navigationTitle("Export")
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
        }
        .preferredColorScheme(.dark)
    }

    private func row(_ title: String, _ detail: String, _ symbol: String) -> some View {
        HStack(spacing: 14) {
            Image(systemName: symbol).font(.title3).foregroundStyle(Theme.accent).frame(width: 30)
            VStack(alignment: .leading, spacing: 2) { Text(title).font(.headline).foregroundStyle(Theme.ink); Text(detail).font(.footnote).foregroundStyle(Theme.muted).multilineTextAlignment(.leading) }
            Spacer()
        }.contentShape(Rectangle())
    }

    private func action(_ f: PlusFeature, _ label: String, _ job: @escaping () async throws -> [URL]) -> some View {
        Button { run(f, f.title, job) } label: { HStack { row(label, f.detail, f.symbol); if !model.plus.isUnlocked { Image(systemName: "lock.fill").foregroundStyle(Theme.muted) } } }
            .buttonStyle(.plain).disabled(working != nil)
    }

    private func run(_ f: PlusFeature, _ name: String, _ job: @escaping () async throws -> [URL]) {
        guard model.plus.isUnlocked else { later(f); return }
        error = nil; working = name
        Task {
            defer { working = nil }
            do { let urls = try await job(); ready.insert(Ready(label: name + " is ready", urls: urls), at: 0); Haptics.good() } catch { self.error = error.localizedDescription }
        }
    }

    /// Close this sheet, then open the Plus sheet once it has gone (two sheets cannot be up at once).
    private func later(_ f: PlusFeature?) {
        dismiss()
        Task { try? await Task.sleep(for: .milliseconds(450)); model.paywall = PaywallRequest(feature: f) }
    }

    private func file(_ data: Data, _ name: String) throws -> URL {
        let safe = rendered.song.title.replacingOccurrences(of: "[^A-Za-z0-9 _-]", with: "", options: .regularExpression).trimmingCharacters(in: .whitespaces)
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let url = dir.appendingPathComponent("\(safe.isEmpty ? "Tom" : safe) \(name)")
        try data.write(to: url, options: .atomic); return url
    }

    private func exact() async throws -> [URL] {
        let s = rendered.song, secs = Double(exactMinutes * 60 + exactSeconds)
        let r = try await Task.detached(priority: .userInitiated) { try Tom.render(s, exactSeconds: secs) }.value
        return [try file(r.wav, "(\(exactMinutes)m\(String(format: "%02d", exactSeconds))s).wav")]
    }
    private func loop() async throws -> [URL] {
        let s = rendered.song
        let r = try await Task.detached(priority: .userInitiated) { try Tom.renderLoop(s) }.value
        return [try file(r.wav, "loop.wav")]
    }
    private func studio() async throws -> [URL] { [try file(await Task.detached(priority: .userInitiated) { [rendered] in rendered.wav24() }.value, "24-bit.wav")] }
    private func stems() async throws -> [URL] {
        guard let bp = blueprint ?? Blueprint(song: rendered.song) else { throw TomError.engine("This song has no parts to separate.") }
        let parts = try await Task.detached(priority: .userInitiated) { try Tom.stems(of: bp) }.value
        return try parts.map { try file($0.song.wav, "\($0.name).wav") }
    }
}
