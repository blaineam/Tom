import SwiftUI

/// Tom's look: a dark machine with a green LCD, and the gecko's green as the one accent.
enum Theme {
    static let body = Color(red: 0.078, green: 0.086, blue: 0.106)
    static let panel = Color(red: 0.114, green: 0.125, blue: 0.157)
    static let panel2 = Color(red: 0.145, green: 0.161, blue: 0.208)
    static let edge = Color(red: 0.184, green: 0.204, blue: 0.259)
    static let ink = Color(red: 0.933, green: 0.941, blue: 0.961)
    static let muted = Color(red: 0.604, green: 0.631, blue: 0.702)
    static let lcd = Color(red: 0.047, green: 0.078, blue: 0.063)
    static let lcdInk = Color(red: 0.624, green: 0.949, blue: 0.722)
    static let accent = Color(red: 0.435, green: 0.812, blue: 0.592)   // the gecko's green
    static let onAccent = Color(red: 0.05, green: 0.12, blue: 0.08)
    static let danger = Color(red: 1.0, green: 0.42, blue: 0.42)

    static func block(_ kind: String) -> Color {
        switch kind {
        // One green family, told apart by depth; the end block is a quiet grey so it never shouts.
        case "intro": return Color(red: 0.24, green: 0.44, blue: 0.40)
        case "verse": return Color(red: 0.40, green: 0.68, blue: 0.62)
        case "build": return Color(red: 0.50, green: 0.74, blue: 0.58)
        case "chorus": return accent
        case "break": return Color(red: 0.26, green: 0.42, blue: 0.40)
        case "outro": return Color(red: 0.32, green: 0.45, blue: 0.40)
        default: return Color(red: 0.30, green: 0.34, blue: 0.40)
        }
    }

    static func track(_ name: String) -> Color {
        switch name {
        case "lead": return Color(red: 0.62, green: 0.95, blue: 0.72)
        case "counter": return Color(red: 0.45, green: 0.78, blue: 1.0)
        case "bells": return Color(red: 0.85, green: 0.7, blue: 1.0)
        case "arp": return Color(red: 1.0, green: 0.62, blue: 0.7)
        case "pad": return Color(red: 0.4, green: 0.55, blue: 0.9)
        case "bass": return Color(red: 0.36, green: 0.82, blue: 0.84)
        default: return Color.white.opacity(0.4)
        }
    }
}

extension Color {
    init(hex: String) {
        let h = hex.trimmingCharacters(in: CharacterSet(charactersIn: "#"))
        let v = UInt64(h, radix: 16) ?? 0x6fcf97
        let r = Double((v >> 16) & 255) / 255, g = Double((v >> 8) & 255) / 255, b = Double(v & 255) / 255
        // Tom never uses yellow, gold, amber or orange: any warm hue (about 15 to 75 degrees) moves to a pink or a lime-green.
        let mx = max(r, g, b), mn = min(r, g, b), d = mx - mn
        if d > 0.08 {
            var hue = mx == r ? (g - b) / d : mx == g ? 2 + (b - r) / d : 4 + (r - g) / d
            hue = (hue * 60).truncatingRemainder(dividingBy: 360); if hue < 0 { hue += 360 }
            if hue >= 15 && hue <= 75 {
                // Spread the replaced styles over cool, distinct hues so two of them never share a dot.
                let cool: [Color] = [Color(red: 0.96, green: 0.48, blue: 0.62), Color(red: 0.55, green: 0.80, blue: 0.95), Color(red: 0.72, green: 0.62, blue: 0.96),
                                     Color(red: 0.42, green: 0.82, blue: 0.80), Color(red: 0.96, green: 0.62, blue: 0.78), Color(red: 0.50, green: 0.62, blue: 0.95)]
                self = cool[Int(v % UInt64(cool.count))]; return
            }
        }
        self.init(red: r, green: g, blue: b)
    }
}

struct Card<Content: View>: View {
    var title: String?
    @ViewBuilder var content: Content
    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            if let title { Text(title).font(.footnote.weight(.semibold)).foregroundStyle(Theme.muted).textCase(.uppercase).tracking(0.6) }
            content
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Theme.panel, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 18, style: .continuous).stroke(Theme.edge, lineWidth: 1))
    }
}

struct PrimaryButtonStyle: ButtonStyle {
    var tint: Color = Theme.accent
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.headline)
            .foregroundStyle(Theme.onAccent)
            #if os(macOS)
            .padding(.horizontal, 18).padding(.vertical, 7).frame(minHeight: 32)
            #else
            .padding(.horizontal, 22).padding(.vertical, 14).frame(minHeight: 48)
            #endif
            .background(tint, in: Capsule())
            .opacity(configuration.isPressed ? 0.8 : 1)
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            .animation(.snappy(duration: 0.15), value: configuration.isPressed)
    }
}
struct SoftButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.subheadline.weight(.semibold))
            .foregroundStyle(Theme.ink)
            #if os(macOS)
            .padding(.horizontal, 14).padding(.vertical, 6).frame(minHeight: 30)
            #else
            .padding(.horizontal, 16).padding(.vertical, 11).frame(minHeight: 44)
            #endif
            .background(Theme.panel2, in: Capsule())
            .overlay(Capsule().stroke(Theme.edge, lineWidth: 1))
            .opacity(configuration.isPressed ? 0.7 : 1)
    }
}

/// Lays children out in rows that wrap, so every option is always visible.
struct WrapLayout: Layout {
    var spacing: CGFloat = 8
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let w = proposal.width ?? 600
        var x: CGFloat = 0, y: CGFloat = 0, row: CGFloat = 0
        for v in subviews {
            let s = v.sizeThatFits(.unspecified)
            if x > 0, x + s.width > w { x = 0; y += row + spacing; row = 0 }
            x += s.width + spacing; row = max(row, s.height)
        }
        return CGSize(width: w, height: y + row)
    }
    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var x = bounds.minX, y = bounds.minY, row: CGFloat = 0
        for v in subviews {
            let s = v.sizeThatFits(.unspecified)
            if x > bounds.minX, x + s.width > bounds.maxX { x = bounds.minX; y += row + spacing; row = 0 }
            v.place(at: CGPoint(x: x, y: y), proposal: ProposedViewSize(s))
            x += s.width + spacing; row = max(row, s.height)
        }
    }
}

/// A set of single-choice chips that wraps onto more rows instead of hiding options off the edge.
struct ChipPicker<T: Hashable>: View {
    let options: [(T, String)]
    @Binding var selection: T
    var color: ((T) -> Color)?
    var body: some View {
        WrapLayout(spacing: 8) {
            ForEach(options, id: \.0) { value, label in
                let on = value == selection
                let tint = color?(value) ?? Theme.accent
                Button { selection = value; Haptics.tick() } label: {
                    HStack(spacing: 6) {
                        if color != nil { Circle().fill(tint).overlay(Circle().stroke(on ? Theme.onAccent : Color.clear, lineWidth: 1.5)).frame(width: 8, height: 8) }
                        Text(label).font(.subheadline.weight(.semibold))
                    }
                    .padding(.horizontal, 14).frame(minHeight: chipHeight)
                    .foregroundStyle(on ? Theme.onAccent : Theme.ink)
                    .background(on ? Theme.accent : Theme.panel2, in: Capsule())
                    .overlay(Capsule().stroke(on ? .clear : Theme.edge, lineWidth: 1))
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
    }
}

#if os(macOS)
let chipHeight: CGFloat = 30
#else
let chipHeight: CGFloat = 40
#endif

struct DialSlider: View {
    let title: String
    let valueText: String
    @Binding var value: Double
    let range: ClosedRange<Double>
    var step: Double = 0.05
    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack { Text(title).font(.subheadline.weight(.medium)); Spacer(); Text(valueText).font(.subheadline.monospacedDigit()).foregroundStyle(Theme.lcdInk) }
            Slider(value: $value, in: range, step: step).tint(Theme.accent)
                .accessibilityLabel(title).accessibilityValue(valueText)
        }
    }
}

@MainActor enum Haptics {
    static func tick() {
        #if os(iOS)
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        #endif
    }
    static func thud() {
        #if os(iOS)
        UIImpactFeedbackGenerator(style: .medium).impactOccurred()
        #endif
    }
    static func good() {
        #if os(iOS)
        UINotificationFeedbackGenerator().notificationOccurred(.success)
        #endif
    }
}

func clock(_ s: Double) -> String { let t = Int(max(0, s)); return String(format: "%d:%02d", t / 60, t % 60) }


/// One look for every drop-down: a field with the current choice and a chevron. Replaces the system picker box.
struct FieldMenu<Content: View>: View {
    let text: String
    @ViewBuilder var content: Content
    var body: some View {
        Menu { content } label: {
            HStack(spacing: 6) {
                Text(text).font(.subheadline.weight(.medium)).foregroundStyle(Theme.ink).lineLimit(1)
                Spacer(minLength: 4)
                Image(systemName: "chevron.up.chevron.down").font(.caption2.weight(.semibold)).foregroundStyle(Theme.muted)
            }
            .padding(.horizontal, 12).frame(maxWidth: .infinity, minHeight: fieldHeight, alignment: .leading)
            .background(Theme.panel2, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).stroke(Theme.edge, lineWidth: 1))
            .contentShape(Rectangle())
        }
        .menuStyle(.button).menuIndicator(.hidden).buttonStyle(.plain)
    }
}

/// A tempo field: the number with minus and plus, in the same field look as the menus.
struct BpmField: View {
    @Binding var value: Int
    var range: ClosedRange<Int> = 50...200
    var unit = "bpm"
    var body: some View {
        HStack(spacing: 0) {
            step("minus", -1)
            Text("\(value) \(unit)").font(.subheadline.weight(.medium).monospacedDigit()).foregroundStyle(Theme.ink).lineLimit(1).fixedSize().frame(maxWidth: .infinity)
            step("plus", 1)
        }
        .frame(maxWidth: 220, minHeight: fieldHeight)
        .background(Theme.panel2, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).stroke(Theme.edge, lineWidth: 1))
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .ignore).accessibilityLabel(unit == "bpm" ? "Tempo" : "Length").accessibilityValue("\(value) \(unit)")
        .accessibilityAdjustableAction { d in value = min(range.upperBound, max(range.lowerBound, value + (d == .increment ? 1 : -1))) }
    }
    private func step(_ icon: String, _ d: Int) -> some View {
        Button { value = min(range.upperBound, max(range.lowerBound, value + d)); Haptics.tick() } label: {
            Image(systemName: icon).font(.caption.weight(.bold)).foregroundStyle(Theme.accent).frame(width: fieldHeight, height: fieldHeight).contentShape(Rectangle())
        }.buttonStyle(.plain)
    }
}

#if os(macOS)
let fieldHeight: CGFloat = 32
#else
let fieldHeight: CGFloat = 44
#endif
