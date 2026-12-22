import SwiftUI
import TomKit

struct ComposerView: View {
    @Environment(AppModel.self) private var model
    @State private var newStyle = ""
    @State private var newLength = "full"

    var body: some View {
        ScrollView {
            VStack(spacing: 18) {
                if let bp = model.blueprint {
                    header(bp)
                    timelineCard(bp)
                    MixerCard()
                    if let id = model.selectedBlock, let blk = bp.blocks.first(where: { $0.id == id }) { Inspector(block: blk, blueprint: bp) }
                    else { Text("Tap a block to change what it plays.").font(.footnote).foregroundStyle(Theme.muted).frame(maxWidth: .infinity).padding(.vertical, 8) }
                } else { empty }
            }
            .padding(20).frame(maxWidth: 1000).frame(maxWidth: .infinity)
        }
        .background(Theme.body)
        .navigationTitle("Composer")
        .toolbarTitleDisplayMode(.inline)
    }

    private var empty: some View {
        Card(title: "Compose a song") {
            Text("Build a whole song, then snap its sections around: change their length, switch instruments on and off, reshape the melody, or ask Tom to surprise you.").font(.subheadline).foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true)
            ChipPicker(options: [("", "Any style")] + model.styles.map { ($0.id, $0.name) }, selection: $newStyle, color: { id in id.isEmpty ? Theme.accent : Color(hex: model.styles.first { $0.id == id }?.color ?? "") })
            ChipPicker(options: [("full", "Full (2 to 3 min)"), ("short", "Short (1 to 2 min)"), ("loop", "Loop")], selection: $newLength)
            HStack {
                Button { model.composeNew(style: newStyle.isEmpty ? nil : newStyle, length: newLength) } label: { Label("Build a whole song", systemImage: "wand.and.stars") }.buttonStyle(PrimaryButtonStyle())
                Menu { ForEach(model.blockTypes.filter { $0.id != "hit" }) { t in Button(t.name) { model.addBlock(t.id) } } } label: { Text("Start from a block") }.menuStyle(.button).buttonStyle(SoftButtonStyle())
            }
            if let e = model.composerError { Label(e, systemImage: "exclamationmark.triangle.fill").font(.footnote).foregroundStyle(Theme.danger) }
        }
    }

    private func header(_ bp: Blueprint) -> some View {
        Card {
            HStack {
                TextField("Song title", text: Binding(get: { bp.title }, set: { t in model.change { $0.title = t } }))
                    .font(.title3.weight(.bold)).textFieldStyle(.plain)
                if model.isComposing { ProgressView().controlSize(.small) }
                Menu {
                    Button { model.composeNew(style: bp.style) } label: { Label("Build a new song", systemImage: "wand.and.stars") }
                    Button { model.finishArrangement(reroll: false) } label: { Label("Finish my song", systemImage: "checkmark.seal") }
                    Button { model.finishArrangement(reroll: true) } label: { Label("Re-roll everything unlocked", systemImage: "dice") }
                    if let s = model.composed?.song {
                        Divider()
                        Button { model.exporting = model.composed } label: { Label("Share and export…", systemImage: "square.and.arrow.up") }
                        Button { model.library.save(s); PlansOffer.finishedSomething(); Haptics.good() } label: { Label("Save to Songs", systemImage: "heart") }
                    }
                    Divider()
                    Button(role: .destructive) { model.clearComposer() } label: { Label("Clear", systemImage: "trash") }
                } label: { Image(systemName: "ellipsis.circle").font(.title2).frame(width: 44, height: 44) }.menuStyle(.button).buttonStyle(.plain).accessibilityLabel("Song actions")
            }
            ChipPicker(options: model.styles.map { ($0.id, $0.name) }, selection: Binding(get: { bp.style }, set: { id in model.change { $0.style = id } }), color: { id in Color(hex: model.styles.first { $0.id == id }?.color ?? "") })
            WrapLayout(spacing: 10) {
                FieldMenu(text: "Key \(bp.key)") { Picker("Key", selection: Binding(get: { bp.key }, set: { k in model.change { $0.key = k } })) { ForEach(["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"], id: \.self) { Text($0).tag($0) } } }
                FieldMenu(text: bp.mode.replacingOccurrences(of: "-", with: " ").capitalized) { Picker("Mode", selection: Binding(get: { bp.mode }, set: { k in model.change { $0.mode = k } })) { ForEach(["major", "minor", "dorian", "mixolydian", "pentatonic", "minor-pentatonic"], id: \.self) { Text($0.replacingOccurrences(of: "-", with: " ").capitalized).tag($0) } } }
                BpmField(value: Binding(get: { bp.bpm }, set: { v in model.change { $0.bpm = v } }))
            }
            Divider().overlay(Theme.edge)
            WrapLayout(spacing: 12) {
                let playing = model.source == .composer && model.player.isPlaying
                Button { model.playComposer() } label: { Label(playing ? "Pause" : "Play song", systemImage: playing ? "pause.fill" : "play.fill").fixedSize() }.buttonStyle(PrimaryButtonStyle()).keyboardShortcut(.space, modifiers: []).disabled(model.composed == nil)
                if let s = model.composed { Text("Runs \(clock(s.seconds))").font(.subheadline.monospacedDigit()).foregroundStyle(Theme.muted) }
                Menu { ForEach(model.blockTypes) { t in Button(t.name) { model.addBlock(t.id) } } } label: { Label("Add block", systemImage: "plus").fixedSize() }.menuStyle(.button).buttonStyle(SoftButtonStyle())
            }
            if let e = model.composerError { Label(e, systemImage: "exclamationmark.triangle.fill").font(.footnote).foregroundStyle(Theme.danger).fixedSize(horizontal: false, vertical: true) }
        }
    }

    private func timelineCard(_ bp: Blueprint) -> some View {
        Card(title: "Timeline") {
            let blocks = bp.blocks
            let unit: CGFloat = 12
            ScrollView(.horizontal, showsIndicators: true) {
                TimelineView(.animation(minimumInterval: 1.0 / 30, paused: !(model.player.isPlaying && model.source == .composer))) { _ in
                    HStack(spacing: 4) {
                        ForEach(Array(blocks.enumerated()), id: \.element.id) { _, b in brick(b, width: max(58, CGFloat(max(b.bars, 2)) * unit)) }
                    }
                    .overlay(alignment: .topLeading) { playhead(blocks, unit: unit) }
                    .padding(.top, 4).padding(.bottom, 14)
                }
            }
            Text("\(blocks.filter { $0.kind != "hit" }.count) sections and an ending · \(blocks.reduce(0) { $0 + $1.bars }) bars").font(.footnote).foregroundStyle(Theme.muted)
        }
    }

    private func brick(_ b: BlockInfo, width: CGFloat) -> some View {
        let on = model.selectedBlock == b.id
        return Button { model.selectedBlock = on ? nil : b.id; Haptics.tick() } label: {
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 4) { Text(b.kind.capitalized).font(.caption.weight(.bold)); if b.locked { Image(systemName: "lock.fill").font(.caption2) } }
                Text(b.kind == "hit" ? "end" : "\(b.bars) bars").font(.caption2.monospacedDigit()).opacity(0.75)
                Spacer(minLength: 0)
                HStack(spacing: 2) { ForEach(["pad", "arp", "bass", "lead", "counter", "bells"], id: \.self) { k in Capsule().fill(.black.opacity(b.layer(k) ? 0.55 : 0.12)).frame(height: 4) } }
            }
            .foregroundStyle(Theme.onAccent)
            .padding(8).frame(width: width, height: 78, alignment: .topLeading)
            .background(Theme.block(b.kind), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).stroke(Theme.ink, lineWidth: on ? 3 : 0))
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(b.kind) block, \(b.bars) bars").accessibilityAddTraits(on ? .isSelected : [])
    }

    @ViewBuilder private func playhead(_ blocks: [BlockInfo], unit: CGFloat) -> some View {
        if model.source == .composer, model.player.song != nil, model.starts.count == blocks.count, model.player.song?.song.link == model.composed?.song.link {
            let t = model.player.currentTime()
            let widths = blocks.map { max(58, CGFloat(max($0.bars, 2)) * unit) }
            let i = (model.starts.lastIndex { $0 <= t }) ?? 0
            let end = i + 1 < model.starts.count ? model.starts[i + 1] : model.composed?.seconds ?? t
            let frac = end > model.starts[i] ? CGFloat((t - model.starts[i]) / (end - model.starts[i])) : 0
            let x = widths.prefix(i).reduce(0) { $0 + $1 + 4 } + widths[i] * min(max(frac, 0), 1)
            Capsule().fill(Theme.accent).frame(width: 14, height: 4).offset(x: x - 7, y: 84)
        }
    }
}

private struct Inspector: View {
    @Environment(AppModel.self) private var model
    let block: BlockInfo
    let blueprint: Blueprint
    private static let progs = ["1-5-6-4", "1-6-4-5", "6-4-1-5", "1-4-5-1", "4-5-1-6", "6-7-1-1", "1-6-3-7", "1-4-6-5", "4-6-7-7", "1-7-6-7"]

    private func set(_ f: @escaping (inout BlockInfo) -> Void) { model.changeBlock(block.id, f) }
    private func mel(_ k: String, _ d: Double) -> Double { block.melody(k)?.double ?? d }
    private func melS(_ k: String, _ d: String) -> String { block.melody(k)?.string ?? d }

    var body: some View {
        Card(title: "\(block.kind.capitalized) block") {
            if block.kind == "hit" {
                Text("The ending lands a tonic chord, a crash and a rising bell sparkle, then rings out.").font(.subheadline).foregroundStyle(Theme.muted)
            } else {
                label("Length")
                BpmField(value: Binding(get: { block.bars }, set: { v in set { $0.bars = v } }), range: 1...32, unit: "bars")
                label("Layers")
                FlowChips(items: Blueprint.layerLabels.map { $0 }, on: { block.layer($0) }, toggle: { k in set { $0.setLayer(k, !$0.layer(k)) } })
                label("Drums")
                ChipPicker(options: ["none", "light", "half", "full", "build"].map { ($0, $0.capitalized) }, selection: Binding(get: { block.layerText("drums").isEmpty ? "none" : block.layerText("drums") }, set: { v in set { $0.setLayerText("drums", v) } }))
                label("Filter sweep")
                ChipPicker(options: [("none", "None"), ("rise", "Open up"), ("fall", "Close down")], selection: Binding(get: { block.layerText("filter").isEmpty ? "none" : block.layerText("filter") }, set: { v in set { $0.setLayerText("filter", v) } }))
                label("Chords")
                FieldMenu(text: block.progression.isEmpty ? "Style's own" : block.progression) {
                    Picker("Chords", selection: Binding(get: { block.progression }, set: { v in set { $0.progression = v } })) {
                        Text("Style's own").tag("")
                        ForEach(Self.progs, id: \.self) { Text($0).tag($0) }
                        if !block.progression.isEmpty && !Self.progs.contains(block.progression) { Text("\(block.progression) (yours)").tag(block.progression) }
                    }
                }
                TextField("or type your own: Imaj7-vi7-ii7-V7", text: Binding(get: { block.progression }, set: { v in set { $0.progression = v } }))
                    .textFieldStyle(.plain).padding(12).background(Theme.lcd, in: RoundedRectangle(cornerRadius: 10)).foregroundStyle(Theme.lcdInk).font(.body)
                    #if os(iOS)
                    .textInputAutocapitalization(.never).autocorrectionDisabled()
                    #endif
                DialSlider(title: "Melody busy-ness", valueText: "\(Int(mel("density", 0.5) * 100))%", value: Binding(get: { mel("density", 0.5) }, set: { v in set { $0.setMelody("density", .number(v)) } }), range: 0...1)
                DialSlider(title: "Syncopation", valueText: "\(Int(mel("syncopation", 0.3) * 100))%", value: Binding(get: { mel("syncopation", 0.3) }, set: { v in set { $0.setMelody("syncopation", .number(v)) } }), range: 0...1)
                label("Melody shape")
                ChipPicker(options: ["arch", "rise", "fall", "wave", "flat"].map { ($0, $0.capitalized) }, selection: Binding(get: { melS("contour", "arch") }, set: { v in set { $0.setMelody("contour", .string(v)) } }))
                label("Phrase form")
                ChipPicker(options: ["AABA", "ABAB", "AAAB", "ABAC", "ABCD"].map { ($0, $0) }, selection: Binding(get: { melS("form", "AABA") }, set: { v in set { $0.setMelody("form", .string(v)) } }))
                label("Register")
                ChipPicker(options: [(0, "Low"), (1, "Mid"), (2, "High")], selection: Binding(get: { Int(mel("octave", 1)) }, set: { v in set { $0.setMelody("octave", .number(Double(v))) } }))
            }
            Divider().overlay(Theme.edge)
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    Button { model.playBlock(block.id) } label: { Label("Play this block", systemImage: "play") }.buttonStyle(SoftButtonStyle())
                    if block.kind != "hit" { Button { model.surprise(block.id) } label: { Label("Surprise me", systemImage: "sparkles") }.buttonStyle(SoftButtonStyle()).disabled(block.locked) }
                    Button { set { $0.locked.toggle() } } label: { Label(block.locked ? "Unlock" : "Lock", systemImage: block.locked ? "lock.open" : "lock") }.buttonStyle(SoftButtonStyle())
                    Button { model.change { $0.move(block.id, by: -1) } } label: { Image(systemName: "arrow.left") }.buttonStyle(SoftButtonStyle()).accessibilityLabel("Move earlier")
                    Button { model.change { $0.move(block.id, by: 1) } } label: { Image(systemName: "arrow.right") }.buttonStyle(SoftButtonStyle()).accessibilityLabel("Move later")
                    if block.kind != "hit" { Button { model.change { $0.duplicate(block.id) } } label: { Label("Copy", systemImage: "plus.square.on.square") }.buttonStyle(SoftButtonStyle()) }
                    Button(role: .destructive) { let id = block.id; model.selectedBlock = nil; model.change { $0.remove(id) } } label: { Label("Delete", systemImage: "trash") }.buttonStyle(SoftButtonStyle())
                }
            }
        }
    }
    private func label(_ s: String) -> some View { Text(s).font(.subheadline.weight(.medium)) }
}

private struct FlowChips: View {
    let items: [(String, String)]
    let on: (String) -> Bool
    let toggle: (String) -> Void
    var body: some View {
        WrapLayout(spacing: 8) {
            ForEach(items, id: \.0) { k, label in
                let isOn = on(k)
                Button { toggle(k); Haptics.tick() } label: {
                    Text(label).font(.subheadline.weight(.semibold)).padding(.horizontal, 14).frame(minHeight: chipHeight)
                        .foregroundStyle(isOn ? Theme.onAccent : Theme.ink).background(isOn ? Theme.accent : Theme.panel2, in: Capsule())
                        .overlay(Capsule().stroke(isOn ? .clear : Theme.edge, lineWidth: 1))
                }.buttonStyle(.plain).accessibilityAddTraits(isOn ? .isSelected : [])
            }
        }
    }
}


/// Optional paid: levels, mute and solo for the four parts while the song plays.
private struct MixerCard: View {
    @Environment(AppModel.self) private var model
    var body: some View {
        @Bindable var model = model
        Card(title: "Mixer") {
            if model.mixerOn {
                ForEach(Array(model.mixerStems.enumerated()), id: \.offset) { i, part in
                    HStack(spacing: 10) {
                        Text(part.name).font(.subheadline.weight(.medium)).frame(width: 74, alignment: .leading)
                        Slider(value: Binding(get: { Double(model.mix.channels[i].level) }, set: { model.mix.channels[i].level = Float($0); model.applyMix() }), in: 0...1.2).tint(Theme.accent)
                        toggle("M", on: model.mix.channels[i].muted, label: "Mute \(part.name)") { model.mix.channels[i].muted.toggle(); model.applyMix() }
                        toggle("S", on: model.mix.channels[i].solo, label: "Solo \(part.name)") { model.mix.channels[i].solo.toggle(); model.applyMix() }
                    }
                }
                Button("Close the mixer") { model.closeMixer() }.buttonStyle(SoftButtonStyle())
            } else {
                Text("Turn the drums, bass, harmony and melody up or down, mute them or solo them while the song plays.").font(.footnote).foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true)
                Button { model.openMixer() } label: { Label(model.plus.isUnlocked ? "Open the mixer" : "Open the mixer (optional extra)", systemImage: model.plus.isUnlocked ? "slider.vertical.3" : "lock") }
                    .buttonStyle(SoftButtonStyle()).disabled(model.composed == nil)
            }
        }
    }
    private func toggle(_ t: String, on: Bool, label: String, action: @escaping () -> Void) -> some View {
        Button { action(); Haptics.tick() } label: {
            Text(t).font(.caption.weight(.bold)).frame(width: 30, height: 28)
                .foregroundStyle(on ? Theme.onAccent : Theme.ink).background(on ? Theme.accent : Theme.panel2, in: RoundedRectangle(cornerRadius: 7))
        }.buttonStyle(.plain).accessibilityLabel(label).accessibilityAddTraits(on ? .isSelected : [])
    }
}
