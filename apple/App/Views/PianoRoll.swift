import SwiftUI
import TomKit

/// The "screen": every note of the song on a dark LCD, with the playhead moving through it. Drag to jump.
struct PianoRoll: View {
    let song: RenderedSong?
    let player: Player
    var accent: Color = Theme.accent
    var height: CGFloat = 170

    var body: some View {
        GeometryReader { geo in
            TimelineView(.animation(minimumInterval: 1.0 / 30, paused: !player.isPlaying)) { _ in
                Canvas { ctx, size in draw(&ctx, size) }
            }
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0).onChanged { g in scrub(g, width: geo.size.width) }, including: song == nil ? .none : .all)
        }
        .frame(height: height)
        .background(Theme.lcd, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(Theme.edge, lineWidth: 1))
        .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay { if song == nil { ProgressView().tint(Theme.lcdInk) } }
        .accessibilityElement()
        .accessibilityLabel("Piano roll")
        .accessibilityValue(song.map { "\(clock(player.currentTime())) of \(clock($0.seconds))" } ?? "Loading")
        .accessibilityAdjustableAction { dir in
            guard let s = song else { return }
            player.seek(to: player.currentTime() + (dir == .increment ? 5 : -5)); _ = s
        }
    }

    private func scrub(_ g: DragGesture.Value, width w: CGFloat) {
        guard let song, player.song?.song.link == song.song.link, w > 0 else { return }
        player.seek(to: song.seconds * Double(max(0, min(1, g.location.x / w))))
    }

    private func draw(_ ctx: inout GraphicsContext, _ size: CGSize) {
        guard let song else { return }
        let secs = max(song.seconds, 0.001)
        let melodic = song.notes.compactMap { $0.midi == nil ? nil : $0 }
        let lo = (melodic.map { $0.midi! }.min() ?? 48) - 1, hi = (melodic.map { $0.midi! }.max() ?? 72) + 1
        let drumBand: CGFloat = 14
        let h = size.height - drumBand - 8
        let beat = 60.0 / max(song.bpm, 1)
        // bar lines
        var t = 0.0
        while t < secs {
            let x = size.width * t / secs
            ctx.fill(Path(CGRect(x: x, y: 0, width: 1, height: size.height)), with: .color(.white.opacity(0.05)))
            t += beat * 4
        }
        let now = player.song?.song.link == song.song.link ? player.currentTime() : -1
        for n in melodic {
            let x = size.width * n.time / secs
            let w = max(2, size.width * n.duration / secs)
            let y = 4 + h * (1 - (n.midi! - lo) / max(hi - lo, 1))
            let past = n.time + n.duration < now
            let live = n.time <= now && now < n.time + n.duration
            let c = Theme.track(n.track)
            let op = live ? 1.0 : (past ? 0.35 : (n.track == "pad" ? 0.35 : 0.85))
            ctx.fill(Path(roundedRect: CGRect(x: x, y: y, width: w, height: n.track == "pad" ? 3 : 5), cornerRadius: 2), with: .color(c.opacity(op)))
        }
        for n in song.notes where n.drum != nil {
            let x = size.width * n.time / secs
            let past = n.time < now
            ctx.fill(Path(CGRect(x: x, y: size.height - drumBand, width: 1.5, height: drumBand - 4)), with: .color(Theme.lcdInk.opacity(past ? 0.25 : 0.6)))
        }
        if now >= 0 {
            let x = size.width * now / secs
            ctx.fill(Path(CGRect(x: x - 1, y: 0, width: 2, height: size.height)), with: .color(Theme.ink.opacity(0.9)))
        }
    }
}
