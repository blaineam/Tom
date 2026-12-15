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
        case "intro": return Color(red: 0.45, green: 0.62, blue: 0.82)
        case "verse": return Color(red: 0.36, green: 0.72, blue: 0.7)
        case "build": return Color(red: 0.95, green: 0.5, blue: 0.5)
        case "chorus": return accent
        case "break": return Color(red: 0.7, green: 0.55, blue: 0.95)
        case "outro": return Color(red: 0.55, green: 0.6, blue: 0.75)
        default: return Color.white.opacity(0.85)
        }
    }

    static func track(_ name: String) -> Color {
        switch name {
        case "lead": return Color(red: 0.62, green: 0.95, blue: 0.72)
        case "counter": return Color(red: 0.45, green: 0.78, blue: 1.0)
        case "bells": return Color(red: 0.85, green: 0.7, blue: 1.0)
        case "arp": return Color(red: 1.0, green: 0.62, blue: 0.7)
        case "pad": return Color(red: 0.4, green: 0.55, blue: 0.9)
        case "bass": return Color(red: 1.0, green: 0.55, blue: 0.36)
        default: return Color.white.opacity(0.4)
        }
    }
}

extension Color {
    init(hex: String) {
        let h = hex.trimmingCharacters(in: CharacterSet(charactersIn: "#"))
        let v = UInt64(h, radix: 16) ?? 0x6fcf97
        self.init(red: Double((v >> 16) & 255) / 255, green: Double((v >> 8) & 255) / 255, blue: Double(v & 255) / 255)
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
            .padding(.horizontal, 22).padding(.vertical, 14)
            .frame(minHeight: 48)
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
            .padding(.horizontal, 16).padding(.vertical, 11)
            .frame(minHeight: 44)
            .background(Theme.panel2, in: Capsule())
            .overlay(Capsule().stroke(Theme.edge, lineWidth: 1))
            .opacity(configuration.isPressed ? 0.7 : 1)
    }
}

/// A row of single-choice chips that scrolls sideways when it must.
struct ChipPicker<T: Hashable>: View {
    let options: [(T, String)]
    @Binding var selection: T
    var color: ((T) -> Color)?
    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                ForEach(options, id: \.0) { value, label in
                    let on = value == selection
                    let tint = color?(value) ?? Theme.accent
                    Button { selection = value; Haptics.tick() } label: {
                        HStack(spacing: 6) {
                            if color != nil { Circle().fill(tint).frame(width: 8, height: 8) }
                            Text(label).font(.subheadline.weight(.semibold))
                        }
                        .padding(.horizontal, 14).frame(minHeight: 40)
                        .foregroundStyle(on ? Theme.onAccent : Theme.ink)
                        .background(on ? tint : Theme.panel2, in: Capsule())
                        .overlay(Capsule().stroke(on ? .clear : Theme.edge, lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(on ? .isSelected : [])
                }
            }
            .padding(.vertical, 2)
        }
        .scrollClipDisabled()
    }
}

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
