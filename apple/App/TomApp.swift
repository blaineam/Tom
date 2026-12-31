import SwiftUI
#if canImport(MillerSuite)
import MillerSuite
#endif
import TomKit
#if os(macOS)
import AppKit
#endif

@main
struct TomApp: App {
    @State private var model = AppModel.shared

    /// `-TomWindow 430x900` opens the window at that size, for screenshot and QA runs; otherwise the normal default.
    static var qaSize: CGSize {
        let parts = (UserDefaults.standard.string(forKey: "TomWindow") ?? "").split(separator: "x").compactMap { Double($0) }
        return parts.count == 2 ? CGSize(width: parts[0], height: parts[1]) : CGSize(width: 1080, height: 760)
    }

    #if os(macOS)
    /// macOS restores a saved window frame over `.defaultSize`, so a `-TomWindow` run also sets the content size directly.
    static func applyQASize() {
        guard UserDefaults.standard.string(forKey: "TomWindow") != nil else { return }
        DispatchQueue.main.async { NSApp.windows.first(where: { $0.isVisible })?.setContentSize(qaSize) }
    }
    #endif

    var body: some Scene {
        WindowGroup {
            RootView()
                .environment(model)
                #if os(macOS)
                .frame(minWidth: 640, minHeight: 480)
                #endif
                .preferredColorScheme(.dark)
                .tint(Theme.accent)
                .task {
                    TomShortcuts.updateAppShortcutParameters()   // refreshes the phrases Siri holds after an update
                    SiriTeaching.stationsAvailable(model.stations)
                    #if canImport(MillerSuite)
                    TomSuite.shared.start(plus: model.plus)
                    #endif
                }
                .onOpenURL { url in model.open(link: url.absoluteString) }
                #if os(macOS)
                .onAppear { Self.applyQASize() }
                #endif
        }
        #if os(macOS)
        .defaultSize(width: Self.qaSize.width, height: Self.qaSize.height)
        .windowResizability(.contentMinSize)
        .commands {
            CommandGroup(after: .appInfo) { Button("Tom Plus and Your Plan…") { model.showPlan() } }
            CommandMenu("Playback") {
                Button(model.player.isPlaying ? "Pause" : "Play") { model.player.toggle() }.keyboardShortcut(.space, modifiers: [])
                Button("New Melody") { model.tab = .melody; model.newMelody() }.keyboardShortcut("n", modifiers: [.command])
                Button("Next Song") { model.radio.next() }.keyboardShortcut(.rightArrow, modifiers: [.command])
            }
        }
        #endif
    }
}

struct RootView: View {
    @Environment(AppModel.self) private var model
    var body: some View {
        @Bindable var model = model
        TabView(selection: $model.tab) {
            Tab("Melody", systemImage: "pianokeys", value: AppTab.melody) { screen { MelodyView() } }
            Tab("Composer", systemImage: "square.stack.3d.up", value: AppTab.composer) { screen { ComposerView() } }
            Tab("Radio", systemImage: "dot.radiowaves.left.and.right", value: AppTab.radio) { screen { RadioView() } }
            Tab("Songs", systemImage: "music.note.list", value: AppTab.songs) { screen { SongsView() } }
        }
        .tabViewStyle(.sidebarAdaptable)
        .animation(.snappy, value: model.player.song != nil)
        .plansOffer()
        .onChange(of: model.tab) { PlansOffer.calmMoment() }
        .sheet(item: $model.paywall) { PaywallView(highlight: $0.feature) }
        .sheet(item: Binding(get: { model.exporting.map { ExportItem(rendered: $0) } }, set: { if $0 == nil { model.exporting = nil } }), onDismiss: {
            PlansOffer.finishedSomething()
            PlansOffer.calmMoment()
        }) { ExportSheet(rendered: $0.rendered, blueprint: model.blueprint) }
        .alert("Tom", isPresented: Binding(get: { model.message != nil && model.tab != .songs }, set: { if !$0 { model.message = nil } })) {
            Button("OK", role: .cancel) {}
        } message: { Text(model.message ?? "") }
    }

    private func screen<V: View>(@ViewBuilder _ v: () -> V) -> some View {
        NavigationStack {
            v().toolbar { ToolbarItem(placement: .primaryAction) { PlanButton() } }
        }
            .safeAreaInset(edge: .bottom) { MiniPlayer() }
            .background(Theme.body)
    }
}

/// Opens the Tom Plus screen from every tab, and shows at a glance whether Plus is on.
struct PlanButton: View {
    @Environment(AppModel.self) private var model
    var body: some View {
        let on = model.plus.isUnlocked
        Group {
        #if canImport(MillerSuite)
        SuitePlansButton(owned: on, colors: [Theme.accent], onColor: Theme.onAccent,
                         title: on ? String(localized: "Your plan") : String(localized: "Tom Plus"), still: model.player.isPlaying) { model.showPlan() }
        #else
        Button { model.showPlan() } label: {
            #if os(iOS)
            // The iPhone's bar drops a label's words and keeps its symbol, and a bare plus reads as "add". Words only, then.
            Text(on ? "My plan" : "Tom Plus").fontWeight(.semibold)
            #else
            Label(on ? "Your plan" : "Tom Plus", systemImage: on ? "checkmark.seal.fill" : "plus.circle").labelStyle(.titleAndIcon)
            #endif
        }
            .tint(Theme.accent)
            .accessibilityLabel(on ? "Your plan" : "Tom Plus")
        #endif
        }
            .accessibilityHint("Shows your current plan and what Tom Plus adds")
            .accessibilityIdentifier("plan-button")
    }
}

struct ExportItem: Identifiable { let rendered: RenderedSong; var id: String { rendered.song.link } }
