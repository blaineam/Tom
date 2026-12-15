import Foundation
import Observation
import SwiftUI
import TomKit

enum AppTab: Hashable { case melody, radio, songs }

@MainActor @Observable
final class AppModel {
    let player = Player()
    let radio: Radio
    let library = Library()
    let styles: [StyleInfo]
    let stations: [StationInfo]

    var tab: AppTab = .melody
    /// What the player is playing, so the right screen shows the controls and the mini player knows where to go back to.
    var source: AppTab = .melody

    // Melody Machine
    var recipe: MelodyRecipe
    var melody: RenderedSong?
    var melodyError: String?
    var isRenderingMelody = false

    /// A song opened from a link or built in Songs.
    var opened: RenderedSong?
    var isBuilding = false
    var message: String?

    private var renderTask: Task<Void, Never>?
    private let recipeKey = "melody.recipe"

    static let shareBase = "https://wemiller.com/tools/tom/app/"

    init() {
        let cat = Tom.catalog()
        styles = cat.styles
        stations = cat.stations
        radio = Radio(player: player)
        if let d = UserDefaults.standard.data(forKey: recipeKey), let r = try? JSONDecoder().decode(MelodyRecipe.self, from: d) {
            recipe = r
        } else if let (_, r) = try? Tom.melody(tag: Tom.randomTag()) {
            recipe = r
        } else {
            recipe = MelodyRecipe(style: "pop", key: "C", mode: "major", bpm: 108, bars: 8, density: 0.5, syncopation: 0.3, contour: "arch", form: "AABA", octave: 1, progression: "", chords: true, bass: true, drums: "light", sound: "", tag: "hello-tom")
        }
        player.onFinish = { [weak self] in self?.songEnded() }
        renderMelody(autoplay: false)
    }

    // MARK: Melody Machine

    func binding<T>(_ path: WritableKeyPath<MelodyRecipe, T>) -> Binding<T> {
        Binding(get: { self.recipe[keyPath: path] }, set: { self.recipe[keyPath: path] = $0; self.scheduleMelody() })
    }

    func chooseStyle(_ id: String) {
        guard let s = styles.first(where: { $0.id == id }) else { return }
        recipe.style = id; recipe.key = s.key; recipe.mode = s.mode; recipe.bpm = Int(s.bpm.rounded()); recipe.progression = ""; recipe.sound = ""
        scheduleMelody()
    }

    func newMelody() {
        let tag = Tom.randomTag()
        guard let (_, r) = try? Tom.melody(tag: tag) else { return }
        recipe = r
        Haptics.thud()
        renderMelody(autoplay: true)
    }

    func setTag(_ text: String) {
        let t = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !t.isEmpty, let (_, r) = try? Tom.melody(tag: t) else { return }
        recipe = r
        renderMelody(autoplay: true)
    }

    /// Dials back to what the seed alone gives.
    func resetDials() {
        guard let (_, r) = try? Tom.melody(tag: recipe.tag) else { return }
        recipe = r
        renderMelody(autoplay: false)
    }

    private func scheduleMelody() {
        renderTask?.cancel()
        renderTask = Task {
            try? await Task.sleep(for: .milliseconds(140))
            if !Task.isCancelled { await self.performMelodyRender(autoplay: false) }
        }
    }

    func renderMelody(autoplay: Bool) {
        renderTask?.cancel()
        renderTask = Task { await performMelodyRender(autoplay: autoplay) }
    }

    private func performMelodyRender(autoplay: Bool) async {
        let r = recipe
        isRenderingMelody = true
        defer { isRenderingMelody = false }
        do {
            let rendered = try await Task.detached(priority: .userInitiated) { try Tom.render(try Tom.melody(recipe: r)) }.value
            if Task.isCancelled { return }
            melodyError = nil
            melody = rendered
            if let d = try? JSONEncoder().encode(r) { UserDefaults.standard.set(d, forKey: recipeKey) }
            if source == .melody, player.song != nil, !autoplay { player.replace(with: rendered) }
            else if autoplay { source = .melody; configureTransport(); player.load(rendered) }
        } catch { if !Task.isCancelled { melodyError = error.localizedDescription } }
    }

    func playMelody() {
        guard let melody else { return }
        if source == .melody, player.song?.song.link == melody.song.link { player.toggle(); return }
        source = .melody; configureTransport(); player.subtitle = "Melody Machine"; player.load(melody)
    }

    // MARK: Songs and links

    /// Play a link (a melody, a whole song or a station) from anywhere: paste box, URL, history.
    func open(link raw: String) {
        let text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return }
        do {
            switch try Tom.decode(text) {
            case .melody(_, let r)?: recipe = r; tab = .melody; renderMelody(autoplay: true)
            case .song(let s)?: play(song: s)
            case .radio(let id)?: if let st = stations.first(where: { $0.id == (id ?? "mix") }) { tab = .radio; tune(st) }
            case nil:
                // A bare phrase is a tag: it makes a melody.
                if let (_, r) = try? Tom.melody(tag: text) { recipe = r; tab = .melody; renderMelody(autoplay: true) }
            }
        } catch { message = error.localizedDescription }
    }

    func play(song s: TomSong) {
        isBuilding = true
        Task {
            defer { isBuilding = false }
            do {
                let r = try await Task.detached(priority: .userInitiated) { try Tom.render(s) }.value
                opened = r; source = .songs; configureTransport(); player.subtitle = "Songs"; player.load(r)
            } catch { message = error.localizedDescription }
        }
    }

    func build(tag: String, style: String?, length: String) {
        let t = tag.trimmingCharacters(in: .whitespacesAndNewlines)
        do { play(song: try Tom.song(tag: t.isEmpty ? Tom.randomTag() : t, length: length, style: style)) } catch { message = error.localizedDescription }
    }

    func tune(_ s: StationInfo) { source = .radio; configureTransport(); radio.tune(to: s); Haptics.thud() }

    // MARK: playback plumbing

    private func configureTransport() {
        if source == .radio {
            player.onNext = { [weak self] in self?.radio.next() }
            player.onPrevious = { [weak self] in self?.radio.previous() }
        } else { player.onNext = nil; player.onPrevious = nil }
    }

    private func songEnded() {
        switch source {
        case .melody: player.seek(to: 0); player.play()          // the Melody Machine loops
        case .radio: radio.next()
        case .songs: break
        }
    }

    /// The song on the player right now, for share and save buttons.
    var current: TomSong? { player.song?.song }

    func shareURL(_ s: TomSong) -> URL { URL(string: Self.shareBase + s.link)! }

    func export(_ r: RenderedSong, midi: Bool) -> URL? {
        let name = r.song.title.replacingOccurrences(of: "[^A-Za-z0-9 _-]", with: "", options: .regularExpression).trimmingCharacters(in: .whitespaces)
        let url = FileManager.default.temporaryDirectory.appendingPathComponent((name.isEmpty ? "Tom" : name) + (midi ? ".mid" : ".wav"))
        do { try (midi ? r.midi : r.wav).write(to: url, options: .atomic); return url } catch { message = "Couldn't prepare the file: \(error.localizedDescription)"; return nil }
    }
}
