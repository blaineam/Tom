import CoreGraphics
import Foundation
import MediaPlayer
#if canImport(UIKit)
import UIKit
typealias PlatformImage = UIImage
#elseif canImport(AppKit)
import AppKit
typealias PlatformImage = NSImage
#endif

/// Cover art for Now Playing, the lock screen and CarPlay. Drawn on the device from the song's genre and title alone:
/// the same song always gets the same cover, no network is used, and warm hues (yellow, gold, amber, orange) never appear.
public enum CoverArt {
    /// A style's colours, read once from the catalog.
    private static let styleColors: [String: String] = {
        Dictionary(uniqueKeysWithValues: Tom.catalog().styles.map { ($0.id, $0.color) })
    }()

    public static func colorHex(forStyle id: String) -> String { styleColors[id] ?? "#6fcf97" }

    /// FNV-1a, so a title always makes the same shapes.
    static func hash(_ s: String) -> UInt64 {
        var h: UInt64 = 0xcbf29ce484222325
        for b in s.utf8 { h = (h ^ UInt64(b)) &* 0x100000001b3 }
        return h
    }

    struct RGB { var r: Double, g: Double, b: Double }

    static func parse(_ hex: String) -> RGB {
        let v = UInt64(hex.trimmingCharacters(in: CharacterSet(charactersIn: "#")), radix: 16) ?? 0x6fcf97
        return RGB(r: Double((v >> 16) & 255) / 255, g: Double((v >> 8) & 255) / 255, b: Double(v & 255) / 255)
    }

    /// Hue in degrees (0 to 360) and the rest of HSB.
    static func hsb(_ c: RGB) -> (h: Double, s: Double, v: Double) {
        let mx = max(c.r, c.g, c.b), mn = min(c.r, c.g, c.b), d = mx - mn
        var h = 0.0
        if d > 0 { h = mx == c.r ? (c.g - c.b) / d : mx == c.g ? 2 + (c.b - c.r) / d : 4 + (c.r - c.g) / d; h = (h * 60).truncatingRemainder(dividingBy: 360); if h < 0 { h += 360 } }
        return (h, mx == 0 ? 0 : d / mx, mx)
    }

    static func rgb(h: Double, s: Double, v: Double) -> RGB {
        let hh = (h.truncatingRemainder(dividingBy: 360) + 360).truncatingRemainder(dividingBy: 360) / 60
        let i = Int(hh) % 6, f = hh - floor(hh)
        let p = v * (1 - s), q = v * (1 - s * f), t = v * (1 - s * (1 - f))
        switch i { case 0: return RGB(r: v, g: t, b: p); case 1: return RGB(r: q, g: v, b: p); case 2: return RGB(r: p, g: v, b: t)
        case 3: return RGB(r: p, g: q, b: v); case 4: return RGB(r: t, g: p, b: v); default: return RGB(r: v, g: p, b: q) }
    }

    /// True when a colour sits in the yellow, gold, amber or orange range.
    static func isWarm(_ c: RGB) -> Bool { let x = hsb(c); return x.s > 0.12 && x.h >= 15 && x.h <= 75 }

    /// The two cover colours for a style: its own hue (moved to green if it was warm) and a neighbour.
    static func palette(style: String) -> (a: RGB, b: RGB) {
        var base = hsb(parse(colorHex(forStyle: style)))
        if base.s > 0.12 && base.h >= 15 && base.h <= 75 { base.h = 155 }
        let a = rgb(h: base.h, s: min(0.85, max(0.45, base.s)), v: 0.82)
        // The second colour is a neighbour; if that hue lands in the warm band, take the other side.
        var hb = base.h + 38
        if hb.truncatingRemainder(dividingBy: 360) >= 10 && hb.truncatingRemainder(dividingBy: 360) <= 80 || hb >= 370 && hb <= 440 { hb = base.h - 38 }
        let b = rgb(h: hb, s: 0.7, v: 0.32)
        return (a, b)
    }

    /// The cover as an image, square, `size` pixels a side.
    public static func image(style: String, title: String, size: Int = 600) -> CGImage? {
        let w = size, h = size
        guard let ctx = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        let pal = palette(style: style)
        let cs = CGColorSpaceCreateDeviceRGB()
        func cg(_ c: RGB, _ a: Double = 1) -> CGColor { CGColor(colorSpace: cs, components: [c.r, c.g, c.b, a])! }
        let size = CGFloat(size)
        // Background: deep colour at the bottom, the style's colour glowing from the top.
        let grad = CGGradient(colorsSpace: cs, colors: [cg(pal.b), cg(RGB(r: pal.b.r * 0.45, g: pal.b.g * 0.45, b: pal.b.b * 0.55))] as CFArray, locations: [0, 1])!
        ctx.drawLinearGradient(grad, start: CGPoint(x: 0, y: size), end: CGPoint(x: 0, y: 0), options: [])
        var seed = hash(style + "|" + title)
        func rnd() -> Double { seed = seed &* 6364136223846793005 &+ 1442695040888963407; return Double((seed >> 33) & 0xFFFFFF) / Double(0x1000000) }
        // Each genre gets one motif; the title moves it about.
        let motif = Int(hash(style) % 4)
        ctx.setBlendMode(.normal)
        switch motif {
        case 0: // rings
            for i in 0..<5 {
                let r = size * (0.16 + 0.13 * CGFloat(i)) + CGFloat(rnd()) * size * 0.04
                let cx = size * (0.35 + 0.3 * CGFloat(rnd())), cy = size * (0.35 + 0.3 * CGFloat(rnd()))
                ctx.setStrokeColor(cg(pal.a, 0.22 + 0.12 * Double(5 - i) / 5)); ctx.setLineWidth(size * 0.018)
                ctx.strokeEllipse(in: CGRect(x: cx - r, y: cy - r, width: r * 2, height: r * 2))
            }
        case 1: // bars, like an equalizer
            let n = 11, gap = size * 0.02, bw = (size * 0.8 - gap * CGFloat(n - 1)) / CGFloat(n)
            for i in 0..<n {
                let bh = size * (0.18 + 0.5 * CGFloat(rnd()))
                ctx.setFillColor(cg(pal.a, 0.35 + 0.4 * rnd()))
                ctx.addPath(CGPath(roundedRect: CGRect(x: size * 0.1 + CGFloat(i) * (bw + gap), y: size * 0.14, width: bw, height: bh), cornerWidth: bw / 2, cornerHeight: bw / 2, transform: nil)); ctx.fillPath()
            }
        case 2: // waves
            for i in 0..<6 {
                let y0 = size * (0.2 + 0.11 * CGFloat(i)), amp = size * (0.03 + 0.04 * CGFloat(rnd())), ph = rnd() * 6.28
                ctx.setStrokeColor(cg(pal.a, 0.25 + 0.5 * rnd())); ctx.setLineWidth(size * 0.016)
                ctx.beginPath()
                for x in stride(from: 0.0, through: Double(size), by: 6) {
                    let y = Double(y0) + Double(amp) * sin(x / Double(size) * 6.28 * 2 + ph)
                    x == 0 ? ctx.move(to: CGPoint(x: x, y: y)) : ctx.addLine(to: CGPoint(x: x, y: y))
                }
                ctx.strokePath()
            }
        default: // dots
            for _ in 0..<26 {
                let r = size * (0.015 + 0.05 * CGFloat(rnd())), cx = size * CGFloat(0.08 + 0.84 * rnd()), cy = size * CGFloat(0.08 + 0.84 * rnd())
                ctx.setFillColor(cg(pal.a, 0.2 + 0.5 * rnd())); ctx.fillEllipse(in: CGRect(x: cx - r, y: cy - r, width: r * 2, height: r * 2))
            }
        }
        // A soft sun in the style's own colour, lower left.
        let glow = CGGradient(colorsSpace: cs, colors: [cg(pal.a, 0.55), cg(pal.a, 0)] as CFArray, locations: [0, 1])!
        ctx.drawRadialGradient(glow, startCenter: CGPoint(x: size * 0.28, y: size * 0.78), startRadius: 0, endCenter: CGPoint(x: size * 0.28, y: size * 0.78), endRadius: size * 0.5, options: [])
        return ctx.makeImage()
    }

    /// Now Playing artwork for a song: made once per style and title, then reused.
    @MainActor public static func artwork(style: String, title: String) -> MPMediaItemArtwork? {
        let key = style + "|" + title
        if let a = cache[key] { return a }
        guard let img = image(style: style, title: title) else { return nil }
        #if canImport(UIKit)
        let platform = UIImage(cgImage: img)
        #else
        let platform = NSImage(cgImage: img, size: NSSize(width: img.width, height: img.height))
        #endif
        let art = makeArtwork(platform, bounds: CGSize(width: img.width, height: img.height))
        if cache.count > 40 { cache.removeAll() }
        cache[key] = art
        return art
    }
    /// MediaPlayer calls this handler on its own queue. It is built outside the main actor so Swift does not tie it to the
    /// main thread (which stops the app the moment Now Playing asks for the picture).
    nonisolated private static func makeArtwork(_ image: PlatformImage, bounds: CGSize) -> MPMediaItemArtwork {
        MPMediaItemArtwork(boundsSize: bounds) { @Sendable _ in image }
    }
    @MainActor private static var cache: [String: MPMediaItemArtwork] = [:]
}
