import SwiftUI
import TomKit

struct MelodyView: View {
    @Environment(AppModel.self) private var model
    @State private var seedText = ""
    @FocusState private var seedFocused: Bool

    private static let keys = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"]
    private static let modes = ["major", "minor", "dorian", "mixolydian", "pentatonic", "minor-pentatonic"]
    private static let majorProgs = ["1-5-6-4", "1-6-4-5", "6-4-1-5", "1-4-5-1", "4-5-1-6", "1-4-6-5", "2-5-1-6", "1-3-4-5"]
    private static let minorProgs = ["6-7-1-1", "1-6-3-7", "1-4-6-5", "6-4-1-5", "4-6-7-7", "1-7-6-7", "1-6-7-1"]

    var body: some View {
        @Bindable var model = model
        ScrollView {
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .top, spacing: 20) { screen.frame(minWidth: 380, maxWidth: 520); dials.frame(minWidth: 400) }.frame(minWidth: 840)
                VStack(spacing: 20) { screen; dials }
            }
            .padding(20)
            .frame(maxWidth: 1180)
            .frame(maxWidth: .infinity)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(Theme.body)
        .navigationTitle("Melody Machine")
        #if os(iOS)
        .navigationBarTitleDisplayMode(.inline)
        #endif
        .onAppear { seedText = model.recipe.tag }
        .onChange(of: model.recipe.tag) { _, t in if !seedFocused { seedText = t } }
    }

    private var playing: Bool { model.source == .melody && model.player.isPlaying }

    private var screen: some View {
        VStack(spacing: 16) {
            Card {
                PianoRoll(song: model.melody, player: model.player, accent: styleColor)
                HStack {
                    Text(metaLine).font(.footnote.monospaced()).foregroundStyle(Theme.lcdInk).lineLimit(1).minimumScaleFactor(0.8)
                    Spacer()
                    if model.isRenderingMelody { ProgressView().controlSize(.small) }
                }
                if let e = model.melodyError { Label(e, systemImage: "exclamationmark.triangle.fill").font(.footnote).foregroundStyle(Theme.danger).fixedSize(horizontal: false, vertical: true) }
                HStack(spacing: 12) {
                    Button { model.playMelody() } label: { Label(playing ? "Pause" : "Play", systemImage: playing ? "pause.fill" : "play.fill").frame(minWidth: 88) }
                        .buttonStyle(PrimaryButtonStyle()).keyboardShortcut(.space, modifiers: [])
                        .disabled(model.melody == nil)
                    Button { model.newMelody() } label: { Label("New melody", systemImage: "dice") }
                        .buttonStyle(SoftButtonStyle()).keyboardShortcut("n", modifiers: [])
                    Spacer(minLength: 0)
                    shareMenu
                }
            }
            Card(title: "Seed") {
                HStack {
                    TextField("a few words", text: $seedText)
                        .textFieldStyle(.plain).font(.body.monospaced()).foregroundStyle(Theme.lcdInk)
                        .padding(12).background(Theme.lcd, in: RoundedRectangle(cornerRadius: 10))
                        .focused($seedFocused).submitLabel(.go)
                        .onSubmit { model.setTag(seedText) }
                        #if os(iOS)
                        .textInputAutocapitalization(.never).autocorrectionDisabled()
                        #endif
                }
                Text("The seed is the melody's name: the same words always give the same tune, on every device. Turning the dials keeps the seed, so you shape this melody. Roll the dice for a new one.")
                    .font(.footnote).foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    private var shareMenu: some View {
        Menu {
            if let m = model.melody {
                ShareLink(item: model.shareURL(m.song), subject: Text(m.song.title), message: Text("Listen to this tune in Tom")) { Label("Share link", systemImage: "link") }
                if let wav = model.export(m, midi: false) { ShareLink(item: wav) { Label("Audio file (WAV)", systemImage: "waveform") } }
                if let mid = model.export(m, midi: true) { ShareLink(item: mid) { Label("MIDI file", systemImage: "pianokeys") } }
                Button { model.library.save(m.song); Haptics.good() } label: { Label(model.library.contains(m.song.link) ? "Saved" : "Save to Songs", systemImage: "heart") }
            }
        } label: { Image(systemName: "square.and.arrow.up").font(.title3).frame(width: 44, height: 44) }
        .menuStyle(.button).buttonStyle(.plain).foregroundStyle(Theme.ink)
        .disabled(model.melody == nil)
        .accessibilityLabel("Share and export")
    }

    private var styleColor: Color { Color(hex: model.styles.first { $0.id == model.recipe.style }?.color ?? "#6fcf97") }

    private var metaLine: String {
        guard let m = model.melody else { return "Writing…" }
        let st = model.styles.first { $0.id == model.recipe.style }?.name ?? ""
        return "\(st) · \(model.recipe.key) \(model.recipe.mode) · \(model.recipe.bpm) bpm · \(clock(m.seconds))"
    }

    // MARK: dials

    private var dials: some View {
        let r = model.recipe
        return VStack(spacing: 16) {
            Card(title: "Style") {
                ChipPicker(options: model.styles.map { ($0.id, $0.name) }, selection: Binding(get: { r.style }, set: { model.chooseStyle($0) }), color: { id in Color(hex: model.styles.first { $0.id == id }?.color ?? "") })
                if let blurb = model.styles.first(where: { $0.id == r.style })?.blurb { Text(blurb).font(.footnote).foregroundStyle(Theme.muted) }
            }
            Card(title: "Feel") {
                HStack(spacing: 12) {
                    menu("Key", model.binding(\.key), Self.keys.map { ($0, $0) })
                    menu("Mode", model.binding(\.mode), Self.modes.map { ($0, $0.replacingOccurrences(of: "-", with: " ")) })
                }
                DialSlider(title: "Tempo", valueText: "\(r.bpm) bpm", value: Binding(get: { Double(r.bpm) }, set: { model.binding(\.bpm).wrappedValue = Int($0) }), range: 60...170, step: 1)
                DialSlider(title: "Busy-ness", valueText: "\(Int(r.density * 100))%", value: model.binding(\.density), range: 0...1)
                DialSlider(title: "Swing and syncopation", valueText: "\(Int(r.syncopation * 100))%", value: model.binding(\.syncopation), range: 0...1)
                label("Length")
                ChipPicker(options: [(4, "4 bars"), (8, "8 bars"), (16, "16 bars")], selection: model.binding(\.bars))
            }
            Card(title: "Tune") {
                label("Shape")
                ChipPicker(options: ["arch", "rise", "fall", "wave", "flat"].map { ($0, $0.capitalized) }, selection: model.binding(\.contour))
                label("Phrase form")
                ChipPicker(options: ["AABA", "ABAB", "AAAB", "ABAC", "ABCD"].map { ($0, $0) }, selection: model.binding(\.form))
                label("Register")
                ChipPicker(options: [(0, "Low"), (1, "Mid"), (2, "High")], selection: model.binding(\.octave))
                label("Sound")
                soundMenu
            }
            Card(title: "Backing") {
                HStack(spacing: 10) {
                    toggleChip("Chords", model.binding(\.chords)); toggleChip("Bass", model.binding(\.bass))
                }
                label("Drums")
                ChipPicker(options: ["none", "light", "half", "full"].map { ($0, $0.capitalized) }, selection: model.binding(\.drums))
                label("Chords")
                chordMenu
                TextField("or type your own: Imaj7-vi7-ii7-V7", text: model.binding(\.progression))
                    .textFieldStyle(.plain).padding(12).background(Theme.lcd, in: RoundedRectangle(cornerRadius: 10)).foregroundStyle(Theme.lcdInk).font(.body.monospaced())
                    #if os(iOS)
                    .textInputAutocapitalization(.never).autocorrectionDisabled()
                    #endif
            }
            Button("Put the dials back for this seed") { model.resetDials() }.buttonStyle(SoftButtonStyle())
        }
    }

    private func label(_ s: String) -> some View { Text(s).font(.subheadline.weight(.medium)).foregroundStyle(Theme.ink) }

    private func menu(_ title: String, _ sel: Binding<String>, _ opts: [(String, String)]) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title).font(.footnote).foregroundStyle(Theme.muted)
            Picker(title, selection: sel) { ForEach(opts, id: \.0) { Text($0.1.capitalized).tag($0.0) } }
                .labelsHidden().pickerStyle(.menu).tint(Theme.accent)
                .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                .padding(.horizontal, 6).background(Theme.panel2, in: RoundedRectangle(cornerRadius: 10))
        }
    }

    private func toggleChip(_ title: String, _ b: Binding<Bool>) -> some View {
        Button { b.wrappedValue.toggle(); Haptics.tick() } label: {
            Label(title, systemImage: b.wrappedValue ? "checkmark.circle.fill" : "circle").font(.subheadline.weight(.semibold))
                .padding(.horizontal, 14).frame(minHeight: 40)
                .foregroundStyle(b.wrappedValue ? Theme.onAccent : Theme.ink)
                .background(b.wrappedValue ? Theme.accent : Theme.panel2, in: Capsule())
        }.buttonStyle(.plain).accessibilityAddTraits(b.wrappedValue ? .isSelected : [])
    }

    private var soundMenu: some View {
        let ids = (SoundCatalog.leads[model.recipe.style] ?? []) + [""]
        return Picker("Sound", selection: model.binding(\.sound)) {
            Text("Style's own").tag("")
            ForEach(ids.filter { !$0.isEmpty }, id: \.self) { Text(SoundCatalog.names[$0] ?? $0).tag($0) }
        }
        .labelsHidden().pickerStyle(.menu).tint(Theme.accent)
        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading).padding(.horizontal, 6).background(Theme.panel2, in: RoundedRectangle(cornerRadius: 10))
    }

    private var chordMenu: some View {
        let minor = model.recipe.mode.contains("minor") || model.recipe.mode == "dorian"
        let presets = minor ? Self.minorProgs : Self.majorProgs
        return Picker("Chords", selection: model.binding(\.progression)) {
            Text("Style's own").tag("")
            ForEach(presets, id: \.self) { Text($0).tag($0) }
            if !model.recipe.progression.isEmpty && !presets.contains(model.recipe.progression) { Text("\(model.recipe.progression) (yours)").tag(model.recipe.progression) }
        }
        .labelsHidden().pickerStyle(.menu).tint(Theme.accent)
        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading).padding(.horizontal, 6).background(Theme.panel2, in: RoundedRectangle(cornerRadius: 10))
    }
}
