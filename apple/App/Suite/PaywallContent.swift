//
//  PaywallContent.swift
//  Tom
//
//  What Tom's paywall shows. Buying stays in the store (TomPaywall.swift), and every price comes from the App Store.
//  Tom ships in English, so these words do too.
//

#if canImport(MillerSuite)
import SwiftUI
import MillerSuite

extension SuiteShowcaseStyle {
    static let tom = SuiteShowcaseStyle(always: .dark, SuiteTheme(background: ["#0F1420", "#16213A"], surface: "#1B2742", surfaceStroke: "#3B455C", accent: ["#177A5E", "#2A63C9"],
                                  textPrimary: "#ffffff", textSecondary: "#B4C2DC", titleDesign: .rounded))
}

extension SuiteShowcaseContent {
    /// - Parameter first: the locked extra that was tapped. Its picture moves to the top.
    @MainActor static func tom(first: PlusFeature? = nil) -> SuiteShowcaseContent {
        func picture(_ name: String, from: CGFloat = 520) -> AnyViewBox { AnyViewBox(PaywallPicture(narrow: "Paywall-\(name)", wide: "Paywall-\(name)-wide", from: from)) }
        var sections: [Section] = [
            .card(.init(title: String(localized: "Every part on its own"),
                        detail: String(localized: "Drums, bass, harmony and melody as separate files that line up."),
                        artHeight: 196, art: picture("every-part-on-its-own"))),
            // The export sheet counts in steps of five seconds, so this doesn't promise "any length".
            .pair(.init(title: String(localized: "Exactly 30 seconds"), detail: String(localized: "Or another length, in 5-second steps."), artHeight: 168, art: picture("exactly-30-seconds", from: 300)),
                  .init(title: String(localized: "Loops with no gap"), detail: String(localized: "For games and apps."), artHeight: 168, art: picture("loops-with-no-gap", from: 300))),
            .card(.init(title: String(localized: "Mix while it plays"),
                        detail: String(localized: "Turn a part up, down or off, live in the Composer."),
                        artHeight: 190, art: picture("mix-while-it-plays"))),
            .pair(.init(title: String(localized: "Studio sound"), detail: String(localized: "24-bit files with room to mix."), artHeight: 168, art: picture("studio-sound", from: 300)),
                  .init(title: String(localized: "Make one with Shortcuts"), detail: String(localized: "It writes a song and hands you the file."), artHeight: 168, art: picture("make-one-with-shortcuts", from: 300))),
        ]
        if let first { sections.insert(sections.remove(at: sectionIndex(first)), at: 0) }
        return SuiteShowcaseContent(
            appName: "Tom",
            headline: String(localized: "Your song,\npiece by piece"),
            subheadline: String(localized: "Split it, mix it and fit it to your video."),
            hero: picture("hero"),
            sections: sections,
            featured: PlusAccess.productIDs,
            preselected: PlusAccess.yearlyID,
            bundlesTitle: String(localized: "Or unlock every app I make"),
            bundles: [
                .init(tier: .suite, title: String(localized: "Miller Suite"), detail: String(localized: "Tom and every utility."),
                      art: AnyViewBox(PaywallBundles.wall(.suite, own: TomSuiteConfig.bundleID, colors: [Color(red: 0.247, green: 0.420, blue: 1.000), Color(red: 0.059, green: 0.639, blue: 0.780)]))),
                .init(tier: .ultimate, title: String(localized: "Ultimate"), detail: String(localized: "Every app and every game."),
                      art: AnyViewBox(PaywallBundles.wall(.ultimate, own: TomSuiteConfig.bundleID, colors: [Color(red: 0.247, green: 0.420, blue: 1.000), Color(red: 0.627, green: 0.169, blue: 0.878)]))),
            ],
            freeNote: String(localized: "Free for everyone: every style and sound, Radio, the Composer, and WAV and MIDI."),
            supportNote: PlusAccess.supportNote,
            termsURL: PlusAccess.termsURL,
            privacyURL: PlusAccess.privacyURL)
    }

    /// Where each extra's picture sits in the page.
    static func sectionIndex(_ feature: PlusFeature) -> Int {
        switch feature { case .stems: 0; case .exactLength, .loop: 1; case .mixer: 2; case .studioWav, .shortcuts: 3 }
    }
}
#endif
