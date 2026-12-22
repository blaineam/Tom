import Foundation

/// What somebody is paying for (or not), in the words the plan screen shows.
public enum PlusPlan: Equatable, Sendable {
    public enum Period: Sendable { case monthly, yearly }
    case lifetime
    /// `ends`: when this paid period is over. `renews`: whether it carries on by itself after that; nil when the store didn't say.
    case subscription(Period, ends: Date?, renews: Bool?)
    /// Tom Plus as part of another plan (Miller Suite). `ends` nil means it never ends.
    case included(in: String, ends: Date?, renews: Bool?)

    public var title: String {
        switch self {
        case .lifetime: "Tom Plus, for good"
        case .subscription(.monthly, _, _): "Tom Plus, monthly"
        case .subscription(.yearly, _, _): "Tom Plus, yearly"
        case .included(let name, _, _): "Tom Plus, included with \(name)"
        }
    }

    public func detail(now: Date = Date(), day: (Date) -> String = { $0.formatted(date: .long, time: .omitted) }) -> String {
        switch self {
        case .lifetime: return "Paid once. It never renews and never ends."
        case .included(_, nil, false?): return "Paid once. It never renews and never ends."
        case .subscription(_, nil, _), .included(_, nil, _): return "Active now."
        case .subscription(_, let ends?, let renews), .included(_, let ends?, let renews):
            // Past the date but still unlocked: Apple is retrying the payment, so a date in the past would only confuse.
            if ends <= now { return "Active now. Apple is still confirming the latest renewal." }
            switch renews {
            case true?: return "Renews on \(day(ends))."
            case false?: return "Won't renew. Yours until \(day(ends))."
            case nil: return "Paid until \(day(ends))."
            }
        }
    }

    /// Whether there's a subscription to manage in Apple's settings.
    public var isSubscription: Bool {
        switch self {
        case .lifetime: false
        case .subscription: true
        case .included(_, let ends, _): ends != nil   // a lifetime has nothing to manage
        }
    }

    private var rank: Int {
        switch self { case .lifetime: 0; case .subscription(.yearly, _, _): 1; case .subscription(.monthly, _, _): 2; case .included: 3 }
    }

    /// Everything that is active, the strongest first and each kind once. Somebody can hold two (a subscription they forgot after
    /// buying it for good), and the screen has to say so or they keep paying.
    public static func ordered(_ plans: [PlusPlan]) -> [PlusPlan] {
        var seen = Set<Int>()
        return plans.sorted { $0.rank < $1.rank }.filter { seen.insert($0.rank).inserted }
    }

    /// True when a Tom Plus subscription is still running although Tom Plus is already owned for good, here or with the Suite.
    public static func paysTwice(_ plans: [PlusPlan]) -> Bool {
        plans.contains { if case .included(_, nil, false?) = $0 { return true } else { return $0 == .lifetime } }
            && plans.contains { if case .subscription(_, _, let renews) = $0 { return renews != false } else { return false } }
    }
}
