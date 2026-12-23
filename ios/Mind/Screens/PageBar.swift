//! What: This file is responsible for the bar above a page: the button of the sidebar, back and
//! forward, the path of the page, and the menu of the page.
//! Why: with no hover and no keyboard shortcuts, each command of a page needs a place to tap.
//! How: the path comes from the store. In a long path, the parts above the page are in one menu, as
//! the "…" of the Mac, because an iPhone has room for only one title.

import MindCore
import SwiftUI

struct PageBar: View {
    let app: AppModel

    var body: some View {
        HStack(spacing: 0) {
            IconButton("sidebar.left", "Sidebar") { app.showsSidebar = true }
            IconButton("arrow.left", "Back") { app.step(forward: false) }
                .disabled(!app.canGo(forward: false))
            IconButton("arrow.right", "Forward") { app.step(forward: true) }
                .disabled(!app.canGo(forward: true))
            path.frame(maxWidth: .infinity, alignment: .leading)
            if case .page(let id) = app.place, let note = app.store.note(id: id) {
                // A new note gets a new menu, thus the counts of the last one do not show.
                NoteMenu(app: app, note: note).id(id)
            }
        }
        .padding(.horizontal, 4)
        .frame(minHeight: Metrics.barHeight)
    }

    @ViewBuilder private var path: some View {
        switch app.place {
        case .library:
            title("Library")
        case .page(let id):
            // The path changes with the tree.
            let _ = app.version
            let notes = app.store.path(id: id)
            HStack(spacing: 4) {
                if notes.count > 1 {
                    Menu {
                        ForEach(notes.dropLast(), id: \.id) { note in
                            Button(note.title.orUntitled) {
                                app.open(note.id)
                            }
                        }
                    } label: {
                        Text("…")
                            .frame(minWidth: 28, minHeight: Metrics.touch)
                            .contentShape(.rect)
                    }
                    .accessibilityLabel("Pages above this page")
                    Text("/").foregroundStyle(Color(Palette.tertiary)).accessibilityHidden(true)
                }
                let name = app.note?.title ?? notes.last?.title ?? ""
                title(name.orUntitled)
            }
        }
    }

    private func title(_ text: String) -> some View {
        Text(text)
            .uiFont(.caption)
            .foregroundStyle(Color(Palette.primary))
            .lineLimit(1)
    }
}

/// The menu of the open page.
private struct NoteMenu: View {
    let app: AppModel
    let note: Note
    @State private var stats: NoteStats?
    @State private var editsIcon = false

    var body: some View {
        Menu {
            if !note.database {
                ControlGroup {
                    Button("Undo", systemImage: "arrow.uturn.backward") { undo(redo: false) }
                    Button("Redo", systemImage: "arrow.uturn.forward") { undo(redo: true) }
                }
            }
            NoteCommands(app: app, note: note)
            Button("Change icon", systemImage: "face.smiling") { editsIcon = true }
            Section {
                Text(stats.map { "Edited \($0.edited)" } ?? "Edited")
                Text(stats.map { "\($0.words) words, \($0.characters) characters" } ?? "Words")
            }
            // The menu opened. SwiftUI keeps the entries of a menu that opened before, and a new
            // identity makes them appear again.
            .onAppear(perform: loadStats)
            // A new icon or title also changes the time of the last edit.
            .id("\(app.note?.saves ?? 0) \(note.icon ?? "") \(note.title)")
        } label: {
            IconFace(icon: "ellipsis")
        }
        .accessibilityLabel("Page menu")
        .modifier(IconAlert(app: app, note: note, shows: $editsIcon))
    }

    private func loadStats() {
        app.run("Mind could not count the words") {
            stats = try await app.store.stats(id: note.id)
        }
    }

    private func undo(redo: Bool) {
        guard let open = app.note else { return }
        open.view?.act { $0.undo(redo: redo) }
    }
}

/// The commands on one note, for the menu of the page and for a long press in a list.
struct NoteCommands: View {
    let app: AppModel
    let note: Note

    var body: some View {
        Group {
            Button(
                note.favourite ? "Remove from favourites" : "Add to favourites",
                systemImage: note.favourite ? "star.slash" : "star"
            ) { app.setFavourite([note.id], !note.favourite) }
            Button("Add a page inside", systemImage: "doc.badge.plus") {
                app.create(inside: note.id)
            }
            Button("Duplicate", systemImage: "doc.on.doc") { app.duplicate(note.id) }
            Button("Move to Trash", systemImage: "trash", role: .destructive) {
                app.trash([note.id])
            }
        }
        // The icons have the colour of the text, as in the menu of a block.
        .tint(nil)
    }
}

/// An alert with a field for the icon of a note.
private struct IconAlert: ViewModifier {
    let app: AppModel
    let note: Note
    @Binding var shows: Bool
    @State private var text = ""

    func body(content: Content) -> some View {
        content.alert("Icon", isPresented: $shows) {
            TextField("Emoji", text: $text)
            Button("Save") {
                // One emoji can have many code points, and it is one `Character`.
                guard let icon = text.trimmingCharacters(in: .whitespaces).first else { return }
                app.setIcon(note.id, String(icon))
            }
            if note.icon != nil {
                Button("Remove", role: .destructive) { app.setIcon(note.id, nil) }
            }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("Type one emoji.")
        }
    }
}
