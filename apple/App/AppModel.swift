import Foundation
import Observation
import SwiftUI
import TomKit

struct PaywallRequest: Identifiable { let id = UUID(); let feature: PlusFeature? }

enum AppTab: Hashable { case melody, composer, radio, songs }

@MainActor @Observable
final class AppModel {
    static let shared = AppModel()
    let player = Player()
    let radio: Radio
    let library = Library()
    let plus = PlusAccess()
    var paywall: PaywallRequest?
    var exporting: RenderedSong?
    let styles: [StyleInfo]
    let stations: [StationInfo]
    let blockTypes = Tom.blockTypes()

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

    // Composer
    var blueprint: Blueprint?
    var composed: RenderedSong?
    /// The optional live mixer: the four stems, and the levels, mutes and solos over them.
    var mixerStems: [(name: String, song: RenderedSong)] = []
    var mix = StemMix(count: 4)
    var mixerOn = false
    var starts: [Double] = []
    var selectedBlock: String?
    var composerError: String?
    var isComposing = false
    private var composeTask: Task<Void, Never>?
    private let blueprintKey = "composer.blueprint"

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
        plus.start()
        applyScreenshotScene()
        if let d = UserDefaults.standard.data(forKey: blueprintKey), let v = try? JSONDecoder().decode(JSONValue.self, from: d) {
            blueprint = Blueprint(root: v); renderComposer(autoplay: false)
        }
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
    func open(link raw: String, edit: Bool = false) {
        let text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return }
        do {
            switch try Tom.decode(text) {
            case .melody(_, let r)?: recipe = r; tab = .melody; renderMelody(autoplay: true)
            case .song(let s)?: if edit { self.edit(s) } else { play(song: s) }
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

    func tune(_ s: StationInfo) { source = .radio; configureTransport(); radio.tune(to: s); Haptics.thud(); if stations.contains(s) { SiriTeaching.played(s) } }

    /// Siri and Shortcuts: tune in and wait until the station is really playing.
    func start(station s: StationInfo) async throws {
        tab = .radio; source = .radio; configureTransport()
        try await radio.tuneAndWait(to: s)
    }

    /// The station somebody named, or every station when they named none.
    func stations(spoken text: String) -> [StationInfo] {
        switch SpokenStation.match(text, ids: stations.map(\.id)) {
        case .station(let id): stations.filter { $0.id == id }
        case .anything: stationsToOffer
        case .unknown: []
        }
    }
    /// A shared station link, if that's what it is.
    func station(link: URL) -> StationInfo? {
        guard case .radio(let id)? = try? Tom.decode(link.absoluteString) else { return nil }
        return stations.first { $0.id == (id ?? "mix") }
    }
    /// For "play Tom", with no station named: the one played last, then the others.
    var stationsToOffer: [StationInfo] { SpokenStation.offer(stations, lastPlayed: radio.history.first?.station) }

    /// The Tom Plus screen: the current plan for somebody who has one, otherwise what Tom Plus adds and its prices. Reachable from every tab and, on the Mac, the app menu.
    func showPlan() { paywall = PaywallRequest(feature: nil) }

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
        case .songs, .composer: break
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


// MARK: Composer
extension AppModel {
    /// Build a brand-new whole song and open it for editing.
    func composeNew(style: String? = nil, length: String = "full") {
        do {
            let song = try Tom.song(tag: Tom.randomTag(), length: length, style: style)
            blueprint = Blueprint(song: song); selectedBlock = nil
            Haptics.thud()
            renderComposer(autoplay: true)
        } catch { composerError = error.localizedDescription }
    }
    func edit(_ s: TomSong) { blueprint = Blueprint(song: s); selectedBlock = nil; tab = .composer; renderComposer(autoplay: false) }

    func change(_ f: (inout Blueprint) -> Void) {
        guard var b = blueprint else { return }
        f(&b)
        b.markEdited()   // an edited song travels in full, not as the tag it started from
        blueprint = b
        composeTask?.cancel()
        composeTask = Task { try? await Task.sleep(for: .milliseconds(250)); if !Task.isCancelled { await self.performCompose(autoplay: false) } }
    }
    func changeBlock(_ id: String, _ f: (inout BlockInfo) -> Void) { change { $0.update(id, f) } }

    func renderComposer(autoplay: Bool) { composeTask?.cancel(); composeTask = Task { await performCompose(autoplay: autoplay) } }

    private func performCompose(autoplay: Bool) async {
        guard let b = blueprint else { return }
        isComposing = true; defer { isComposing = false }
        do {
            let (r, tl) = try await Task.detached(priority: .userInitiated) { (try Tom.render(blueprint: b), try Tom.timeline(b)) }.value
            if Task.isCancelled { return }
            composerError = nil; composed = r; starts = tl.starts
            mixerOn = false; mixerStems = []   // the song changed, so the stems are stale
            if let d = try? JSONEncoder().encode(b.root) { UserDefaults.standard.set(d, forKey: blueprintKey) }
            if autoplay { source = .composer; configureTransport(); player.subtitle = "Composer"; player.load(r) }
            else if source == .composer, player.song != nil, player.song?.song.title != "solo" { player.replace(with: r) }
        } catch { if !Task.isCancelled { composerError = error.localizedDescription } }
    }

    func playComposer() {
        guard let c = composed else { return }
        if source == .composer, player.song?.song.link == c.song.link { player.toggle(); return }
        source = .composer; configureTransport(); player.subtitle = "Composer"; player.load(c)
    }

    /// Optional paid: opens the live mixer (renders the stems once) and plays the mix.
    func openMixer() {
        guard plus.isUnlocked else { paywall = PaywallRequest(feature: .mixer); return }
        guard let b = blueprint else { return }
        Task {
            do {
                let parts = try await Task.detached(priority: .userInitiated) { try Tom.stems(of: b) }.value
                mixerStems = parts; mix = StemMix(count: parts.count); mixerOn = true
                applyMix(restart: true)
            } catch { composerError = error.localizedDescription }
        }
    }
    func closeMixer() { mixerOn = false; mixerStems = []; if source == .composer, let c = composed { player.replace(with: c) } }
    func applyMix(restart: Bool = false) {
        guard mixerOn, let m = Tom.mix(mixerStems.map(\.song), with: mix) else { return }
        if restart || player.song?.song.link != m.song.link { source = .composer; configureTransport(); player.subtitle = "Composer · mixer"; player.load(m) }
        else { player.replace(with: m) }
    }

    func playBlock(_ id: String) {
        guard let b = blueprint else { return }
        Task {
            do {
                let r = try await Task.detached(priority: .userInitiated) { try Tom.render(blueprint: b.solo(id)) }.value
                source = .composer; configureTransport(); player.subtitle = "Composer · one block"; player.load(r)
            } catch { composerError = error.localizedDescription }
        }
    }

    func surprise(_ id: String) {
        guard let b = blueprint, let blk = b.blocks.first(where: { $0.id == id }) else { return }
        var unlocked = blk; unlocked.locked = false
        do { var n = try Tom.autoBlock(in: b, block: unlocked); n.locked = blk.locked; change { $0.update(id) { $0 = n } }; Haptics.tick() } catch { composerError = error.localizedDescription }
    }
    func finishArrangement(reroll: Bool) {
        guard let b = blueprint else { return }
        do { blueprint = try Tom.autoFill(b, reroll: reroll); renderComposer(autoplay: false); Haptics.good() } catch { composerError = error.localizedDescription }
    }
    func addBlock(_ kind: String) {
        do { let nb = try Tom.makeBlock(kind); if blueprint == nil { composeNew() }; change { $0.insert(nb, after: self.selectedBlock) }; selectedBlock = BlockInfo(raw: nb).id } catch { composerError = error.localizedDescription }
    }
    func clearComposer() { composeTask?.cancel(); blueprint = nil; composed = nil; starts = []; selectedBlock = nil; UserDefaults.standard.removeObject(forKey: blueprintKey); if source == .composer { player.stop() } }
}


// MARK: screenshots and QA
extension AppModel {
    /// `-TomScene melody|composer|radio|songs|plan` (with `-TomSilent YES`) opens a fixed, silent, deterministic screen for
    /// the screenshot and QA runs in the Hank guest. Does nothing without the argument. Debug builds: `plan` opens on the purchase in
    /// `TOM_PLAN_FOCUS`, with the prices in `TOM_PLAN_PRICES` (see TomPaywall.swift), or on the current plan with `TOM_PLUS=1`.
    func applyScreenshotScene() {
        let d = UserDefaults.standard
        guard let scene = d.string(forKey: "TomScene") else { return }
        if d.bool(forKey: "TomSilent") { player.volume = 0 }
        switch scene {
        case "melody":
            if let (_, r) = try? Tom.melody(tag: "sunset-drive") { recipe = r }
            tab = .melody; renderMelody(autoplay: true)
        case "composer":
            if let s = try? Tom.song(tag: "golden-hour", length: "short", style: d.string(forKey: "TomStyle") ?? "pop") {
                blueprint = Blueprint(song: s)
                selectedBlock = blueprint?.blocks.first { $0.kind == "chorus" }?.id
                tab = .composer; renderComposer(autoplay: true)
            }
        case "radio":
            tab = .radio
            if let st = stations.first(where: { $0.id == (d.string(forKey: "TomStation") ?? "jazz") }) { source = .radio; configureTransport(); radio.tune(to: st, seed: "screenshots") }
        case "songs":
            tab = .songs
            for (tag, style) in [("moonlit-harbor", "lofi"), ("quiet-owl-7", "jazz"), ("neon-tide-3", "synthwave")] {
                if let s = try? Tom.song(tag: tag, length: "short", style: style) { library.save(s) }
            }
        case "plan": showPlan()
        default: break
        }
    }
}
