import SwiftUI
import TomKit

struct SongsView: View {
    @Environment(AppModel.self) private var model
    @State private var tag = ""
    @State private var style = ""          // empty = let the tag choose
    @State private var length = "full"
    @State private var link = ""
    @State private var renaming: SavedSong?
    @State private var newName = ""

    var body: some View {
        ScrollView {
            VStack(spacing: 20) {
                makeCard
                openCard
                saved
            }
            .padding(20).frame(maxWidth: 900).frame(maxWidth: .infinity)
        }
        .background(Theme.body)
        .navigationTitle("Songs")
        .toolbarTitleDisplayMode(.inline)
        .alert("Rename", isPresented: Binding(get: { renaming != nil }, set: { if !$0 { renaming = nil } })) {
            TextField("Name", text: $newName)
            Button("Save") { if let r = renaming, !newName.trimmingCharacters(in: .whitespaces).isEmpty { model.library.rename(r.link, to: newName) } }
            Button("Cancel", role: .cancel) {}
        }
    }

    private var makeCard: some View {
        Card(title: "Make a song") {
            Text("Give Tom a few words and it writes a whole song: intro, verses, choruses, a build and an ending.").font(.subheadline).foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true)
            TextField("any words, or leave blank to surprise me", text: $tag)
                .textFieldStyle(.plain).padding(12).background(Theme.lcd, in: RoundedRectangle(cornerRadius: 10)).foregroundStyle(Theme.lcdInk).font(.body)
                .submitLabel(.go).onSubmit(build)
                #if os(iOS)
                .textInputAutocapitalization(.never).autocorrectionDisabled()
                #endif
            ChipPicker(options: [("", "Any style")] + model.styles.map { ($0.id, $0.name) }, selection: $style, color: { id in id.isEmpty ? Theme.accent : Color(hex: model.styles.first { $0.id == id }?.color ?? "") })
            ChipPicker(options: [("full", "Full (about 3 min)"), ("short", "Short (about 1 min)"), ("loop", "Loop")], selection: $length)
            Button(action: build) {
                HStack { if model.isBuilding { ProgressView().tint(Theme.onAccent) } else { Image(systemName: "wand.and.stars") }; Text(model.isBuilding ? "Writing…" : "Build a song") }
            }.buttonStyle(PrimaryButtonStyle()).disabled(model.isBuilding)
            if let m = model.message { Label(m, systemImage: "exclamationmark.triangle.fill").font(.footnote).foregroundStyle(Theme.danger) }
        }
    }

    private func build() { model.build(tag: tag, style: style.isEmpty ? nil : style, length: length); Haptics.thud() }

    private var openCard: some View {
        Card(title: "Open a link") {
            HStack {
                TextField("paste a Tom link or a tag", text: $link)
                    .textFieldStyle(.plain).padding(12).background(Theme.lcd, in: RoundedRectangle(cornerRadius: 10)).foregroundStyle(Theme.lcdInk).font(.body)
                    .submitLabel(.go).onSubmit(openLink)
                    #if os(iOS)
                    .textInputAutocapitalization(.never).autocorrectionDisabled().keyboardType(.URL)
                    #endif
                Button("Open", action: openLink).buttonStyle(SoftButtonStyle()).disabled(link.trimmingCharacters(in: .whitespaces).isEmpty)
            }
            Text("Links from the Tom website work here too, melodies, songs and stations alike.").font(.footnote).foregroundStyle(Theme.muted)
        }
    }
    private func openLink() { model.open(link: link); link = "" }

    @ViewBuilder private var saved: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(model.library.songs.isEmpty ? "Saved" : "Saved · \(model.library.songs.count)").font(.title3.weight(.bold))
            if model.library.songs.isEmpty {
                VStack(spacing: 8) {
                    Image(systemName: "heart").font(.system(size: 30)).foregroundStyle(Theme.accent)
                    Text("Nothing saved yet").font(.headline)
                    Text("Tap the heart on a melody, a Radio song or a song you built and it lands here.").font(.footnote).foregroundStyle(Theme.muted).multilineTextAlignment(.center)
                }.frame(maxWidth: .infinity).padding(.vertical, 28)
                .background(Theme.panel, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
            } else {
                Card {
                    ForEach(model.library.songs) { s in
                        row(s)
                        if s.id != model.library.songs.last?.id { Divider().overlay(Theme.edge) }
                    }
                }
            }
        }
    }

    private func row(_ s: SavedSong) -> some View {
        HStack(spacing: 12) {
            Button { model.open(link: s.link) } label: {
                HStack(spacing: 12) {
                    Image(systemName: "play.circle.fill").font(.title2).foregroundStyle(Theme.accent).accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: 2) { Text(s.title).font(.body.weight(.medium)).lineLimit(1); Text("\(model.styles.first { $0.id == s.style }?.name ?? "Song") · saved \(s.savedAt.formatted(date: .abbreviated, time: .omitted))" + (s.seconds.map { " · \(Int($0) / 60):" + String(format: "%02d", Int($0) % 60) } ?? "")).font(.caption).foregroundStyle(Theme.muted).lineLimit(1) }
                    Spacer()
                }.contentShape(Rectangle())
            }.buttonStyle(.plain)
            .task(id: s.id) {
                guard s.seconds == nil, case .song(let song)? = try? Tom.decode(s.link) else { return }
                if let r = try? await Task.detached(priority: .utility, operation: { try Tom.render(song) }).value { model.library.setSeconds(s.link, r.seconds) }
            }
            Menu {
                if let url = URL(string: AppModel.shareBase + s.link) { ShareLink(item: url) { Label("Share link", systemImage: "link") } }
                Button { newName = s.title; renaming = s } label: { Label("Rename", systemImage: "pencil") }
                Button { model.open(link: s.link, edit: true) } label: { Label("Edit in Composer", systemImage: "square.stack.3d.up") }
                Button(role: .destructive) { model.library.remove(s.link) } label: { Label("Remove", systemImage: "trash") }
            } label: { Image(systemName: "ellipsis.circle").font(.title3).frame(width: 44, height: 44) }
            .menuStyle(.button).buttonStyle(.plain).foregroundStyle(Theme.muted).accessibilityLabel("More for \(s.title)")
        }
    }
}
