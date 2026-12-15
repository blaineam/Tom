import SwiftUI
import TomKit

/// Keeps what's playing in reach from every tab.
struct MiniPlayer: View {
    @Environment(AppModel.self) private var model
    var body: some View {
        if let song = model.player.song, model.tab != model.source {
            HStack(spacing: 12) {
                Button { model.tab = model.source } label: {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(song.song.title).font(.subheadline.weight(.semibold)).lineLimit(1)
                        Text(model.player.subtitle).font(.caption).foregroundStyle(Theme.muted)
                    }.frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
                }.buttonStyle(.plain)
                Button { model.player.toggle() } label: { Image(systemName: model.player.isPlaying ? "pause.fill" : "play.fill").font(.title3).frame(width: 44, height: 44) }
                    .buttonStyle(.plain).accessibilityLabel(model.player.isPlaying ? "Pause" : "Play")
                if model.source == .radio { Button { model.radio.next() } label: { Image(systemName: "forward.fill").frame(width: 44, height: 44) }.buttonStyle(.plain).accessibilityLabel("Next song") }
            }
            .padding(.horizontal, 16).padding(.vertical, 6)
            .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 18, style: .continuous).stroke(Theme.edge, lineWidth: 1))
            .padding(.horizontal, 12).padding(.bottom, 6)
            .transition(.move(edge: .bottom).combined(with: .opacity))
        }
    }
}
