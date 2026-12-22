import SwiftUI
import TomKit

struct RadioView: View {
    @Environment(AppModel.self) private var model
    private var radio: Radio { model.radio }
    private var player: Player { model.player }
    @State private var pickingMix = false
    private var live: Bool { model.source == .radio && radio.station != nil }

    var body: some View {
        ScrollView {
            VStack(spacing: 20) {
                nowPlaying
                stationGrid
                history
            }
            .padding(20).frame(maxWidth: 900).frame(maxWidth: .infinity)
        }
        .background(Theme.body)
        .navigationTitle("Radio")
        .toolbarTitleDisplayMode(.inline)
    }

    private var nowPlaying: some View {
        Card {
            if live, let now = radio.now {
                let color = Color(hex: model.styles.first { $0.id == now.song.style }?.color ?? "#6fcf97")
                Text("\(radio.station?.name ?? "") Radio".uppercased()).font(.caption.weight(.bold)).tracking(1.2).foregroundStyle(Theme.accent)
                Text(now.song.title).font(.title2.weight(.bold)).lineLimit(2).minimumScaleFactor(0.8)
                Text("\(model.styles.first { $0.id == now.song.style }?.name ?? "") · \(now.song.key) \(now.song.mode) · \(Int(now.song.bpm.rounded())) bpm")
                    .font(.footnote.monospaced()).foregroundStyle(Theme.lcdInk)
                PianoRoll(song: now, player: player, accent: color, height: 120)
                RollLegend(song: now)
                progress(now)
                controls(now)
                Text(Self.keepsPlaying)
                    .font(.footnote).foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true)
            } else if radio.isPreparing {
                HStack(spacing: 12) { ProgressView(); Text("Writing the first song…").foregroundStyle(Theme.muted) }.frame(maxWidth: .infinity, minHeight: 120)
            } else {
                VStack(spacing: 8) {
                    Image(systemName: "dot.radiowaves.left.and.right").font(.system(size: 34)).foregroundStyle(Theme.accent)
                    Text("Pick a station").font(.title3.weight(.semibold))
                    Text("Tom writes a never-ending run of new songs in the style you choose.").font(.subheadline).foregroundStyle(Theme.muted).multilineTextAlignment(.center)
                    if let e = radio.error { Text(e).font(.footnote).foregroundStyle(Theme.danger) }
                }.frame(maxWidth: .infinity, minHeight: 130)
            }
        }
    }

    private func progress(_ now: RenderedSong) -> some View {
        TimelineView(.animation(minimumInterval: 0.25, paused: !player.isPlaying)) { _ in
            let t = player.currentTime()
            VStack(spacing: 4) {
                Slider(value: Binding(get: { t }, set: { player.seek(to: $0) }), in: 0...max(now.seconds, 1)).tint(Theme.accent)
                    .accessibilityLabel("Position").accessibilityValue("\(clock(t)) of \(clock(now.seconds))")
                HStack { Text(clock(t)); Spacer(); Text(clock(now.seconds)) }.font(.caption.monospacedDigit()).foregroundStyle(Theme.muted)
            }
        }
    }

    private func controls(_ now: RenderedSong) -> some View {
        HStack(spacing: 18) {
            Button { radio.previous() } label: { Image(systemName: "backward.fill").font(.title2).frame(width: 52, height: 52) }
                .disabled(!radio.canGoBack).accessibilityLabel("Previous song")
            Button { player.toggle() } label: {
                ZStack {
                    Circle().fill(Theme.accent).frame(width: 68, height: 68)
                    if player.isLoading { ProgressView().tint(Theme.onAccent) } else { Image(systemName: player.isPlaying ? "pause.fill" : "play.fill").font(.title).foregroundStyle(Theme.onAccent) }
                }
            }.accessibilityLabel(player.isPlaying ? "Pause" : "Play").keyboardShortcut(.space, modifiers: [])
            Button { radio.next() } label: { Image(systemName: "forward.fill").font(.title2).frame(width: 52, height: 52) }
                .accessibilityLabel("Next song")
            Spacer()
            let saved = model.library.contains(now.song.link)
            Button { model.library.toggle(now.song); Haptics.good() } label: { Image(systemName: saved ? "heart.fill" : "heart").font(.title3).foregroundStyle(saved ? Theme.accent : Theme.ink).frame(width: 44, height: 44) }
                .accessibilityLabel(saved ? "Remove from Songs" : "Save to Songs")
            Button { model.exporting = now } label: { Image(systemName: "square.and.arrow.up").font(.title3).frame(width: 44, height: 44) }
                .accessibilityLabel("Share or export this song")
        }
        .buttonStyle(.plain).foregroundStyle(Theme.ink)
    }

    private var stationGrid: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Stations").font(.title3.weight(.bold))
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 190), spacing: 12)], spacing: 12) {
                ForEach(model.stations) { st in
                    let info = model.styles.first { $0.id == st.id }
                    let color = Color(hex: info?.color ?? "#6fcf97")
                    let on = live && radio.station?.id == st.id
                    Button { model.tune(st) } label: {
                        VStack(alignment: .leading, spacing: 6) {
                            HStack { Circle().fill(color).frame(width: 10, height: 10); Spacer(); Image(systemName: player.isPlaying ? "waveform" : "pause.fill").foregroundStyle(Theme.accent).symbolEffect(.variableColor.iterative, isActive: player.isPlaying).opacity(on ? 1 : 0) }
                            Text(st.name).font(.headline)
                            Text(info?.blurb ?? "Every style, shuffled").font(.caption).foregroundStyle(Theme.muted).multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
                        }
                        .padding(14).frame(maxWidth: .infinity, minHeight: 132, alignment: .topLeading)
                        .background(Theme.panel, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                        .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(on ? Theme.accent : Theme.edge, lineWidth: on ? 2 : 1))
                    }
                    .buttonStyle(.plain).accessibilityLabel("\(st.name) station").accessibilityAddTraits(on ? .isSelected : [])
                }
                customMixCard
            }
        }
    }

    private var customMixCard: some View {
        let on = live && CustomMix.isCustom(radio.station)
        return Button { pickingMix = true } label: {
            VStack(alignment: .leading, spacing: 6) {
                HStack { Image(systemName: "slider.horizontal.3").foregroundStyle(Theme.accent); Spacer(); Image(systemName: "waveform").foregroundStyle(Theme.accent).opacity(on ? 1 : 0) }
                Text(CustomMix.stationName).font(.headline)
                Text("Pick the genres you like and hear one radio across just those.").font(.caption).foregroundStyle(Theme.muted).multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
            }
            .padding(14).frame(maxWidth: .infinity, minHeight: 132, alignment: .topLeading)
            .background(Theme.panel, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(on ? Theme.accent : Theme.edge, lineWidth: on ? 2 : 1))
        }
        .buttonStyle(.plain).accessibilityLabel("Custom mix station").accessibilityAddTraits(on ? .isSelected : [])
        .sheet(isPresented: $pickingMix) { CustomMixSheet().environment(model) }
    }

    @ViewBuilder private var history: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Songs you've heard").font(.title3.weight(.bold))
            if radio.history.isEmpty {
                Text("Every song Radio plays shows up here, so you can play it again or save it. It's all kept on this device.").font(.footnote).foregroundStyle(Theme.muted)
            } else {
                Card {
                    ForEach(radio.history.prefix(30)) { h in
                        HStack(spacing: 12) {
                            Button { model.source = .radio; radio.replay(h.link) } label: {
                                HStack(spacing: 12) {
                                    Circle().fill(Color(hex: model.styles.first { $0.id == h.style }?.color ?? "#6fcf97")).frame(width: 10, height: 10)
                                    VStack(alignment: .leading, spacing: 2) { Text(h.title).font(.body.weight(.medium)); Text("\(h.station) · \(h.playedAt.formatted(.relative(presentation: .named)))").font(.caption).foregroundStyle(Theme.muted) }
                                    Spacer()
                                }.contentShape(Rectangle())
                            }.buttonStyle(.plain)
                            let saved = model.library.contains(h.link)
                            Button {
                                if saved { model.library.remove(h.link) } else { model.library.save(h.link, title: h.title, style: h.style); PlansOffer.finishedSomething() }
                                Haptics.tick()
                            } label: {
                                Image(systemName: saved ? "heart.fill" : "heart").foregroundStyle(saved ? Theme.accent : Theme.muted).frame(width: 44, height: 44)
                            }.buttonStyle(.plain).accessibilityLabel(saved ? "Remove from Songs" : "Save to Songs")
                        }
                        if h.id != radio.history.prefix(30).last?.id { Divider().overlay(Theme.edge) }
                    }
                }
            }
        }
    }
}

private extension RadioView {
    static var keepsPlaying: String {
        #if os(macOS)
        "Every song is brand new, written as you listen. It keeps playing when you switch apps, and your media keys and Now Playing control it."
        #else
        "Every song is brand new, written as you listen. It keeps playing with the screen locked, and the lock screen shows the song with play, pause and next."
        #endif
    }
}


/// Choose the genres for the Custom mix, then start one radio across them. The picks are remembered on this device.
struct CustomMixSheet: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var picked: Set<String> = []

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Custom mix").font(.title2.weight(.bold))
            Text("Tick the genres you want. Radio plays new songs across just those.").font(.subheadline).foregroundStyle(Theme.muted)
            HStack {
                Button("All") { picked = Set(model.styles.map(\.id)) }
                Button("None") { picked = [] }
                Spacer()
                Text("\(picked.count) of \(model.styles.count)").font(.caption.monospacedDigit()).foregroundStyle(Theme.muted)
            }.buttonStyle(SoftButtonStyle())
            ScrollView {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 150), spacing: 10)], spacing: 10) {
                    ForEach(model.styles) { st in
                        let on = picked.contains(st.id)
                        Button { if on { picked.remove(st.id) } else { picked.insert(st.id) } } label: {
                            HStack(spacing: 8) {
                                Circle().fill(Color(hex: st.color)).frame(width: 10, height: 10)
                                Text(st.name).font(.subheadline.weight(.medium)).lineLimit(1)
                                Spacer(minLength: 0)
                                Image(systemName: on ? "checkmark.circle.fill" : "circle").foregroundStyle(on ? Theme.accent : Theme.muted)
                            }
                            .padding(.horizontal, 12).frame(height: 44)
                            .background(Theme.panel, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                            .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).stroke(on ? Theme.accent : Theme.edge, lineWidth: on ? 2 : 1))
                        }
                        .buttonStyle(.plain).accessibilityLabel(st.name).accessibilityAddTraits(on ? .isSelected : [])
                    }
                }
            }
            HStack {
                Button("Cancel") { dismiss() }.buttonStyle(SoftButtonStyle())
                Spacer()
                Button("Start radio") { start() }.buttonStyle(SoftButtonStyle()).disabled(CustomMix.station(styles: Array(picked), catalog: model.styles) == nil)
            }
        }
        .padding(20).frame(minWidth: 320, idealWidth: 440, minHeight: 420)
        .background(Theme.body)
        .onAppear { picked = Set(CustomMix.saved(catalog: model.styles)) }
    }

    private func start() {
        let ids = Array(picked)
        guard let st = CustomMix.station(styles: ids, catalog: model.styles) else { return }
        CustomMix.save(ids)
        model.tune(st)
        dismiss()
    }
}
