//! What: This file is responsible for the sidebar: the search, the Library, the settings, the
//! favourites, and the tree of all the notes.
//! Why: the user finds and moves the notes here, as in the sidebar of the Mac app.
//! How: a stack with one row for each note that shows. The core gives the rows. A tap opens a note, a
//! tap on the chevron opens the notes inside it, and a long press shows its commands. A long press
//! and a move drags the row. The place of the finger on a row goes to the core, which tells the place
//! of the drop.

import MindCore
import SwiftUI
import UniformTypeIdentifiers

struct Sidebar: View {
    let app: AppModel
    @Binding var sheet: RootView.Sheet?
    /// The note that the finger drags, and the drop under it.
    @State private var drag = RowDrag()
    /// The height of the list of notes.
    @State private var height: CGFloat = 0

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Button { sheet = .settings } label: {
                    Text(app.name.isEmpty ? "Mind" : app.name)
                        .uiFont(.body, weight: .semibold)
                        .foregroundStyle(Color(Palette.primary))
                        .lineLimit(1)
                        .frame(minHeight: Metrics.touch)
                        .contentShape(.rect)
                }
                .accessibilityHint("Opens the settings")
                Spacer()
                IconButton("square.and.pencil", "New page") { app.create() }
            }
            .padding(.leading, 16)
            entry("Search", "magnifyingglass") { sheet = .search }
            entry("Library", "books.vertical") { app.openLibrary() }
            entry("Settings", "gearshape") { sheet = .settings }
            notes
        }
    }

    private func entry(_ name: String, _ icon: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 8) {
                Image(systemName: icon).frame(minWidth: 24)
                Text(name)
                Spacer()
            }
            .uiFont(.body)
            .foregroundStyle(Color(Palette.secondary))
            .padding(.horizontal, 16)
            .frame(minHeight: Metrics.touch)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
    }

    private var notes: some View {
        ScrollView {
            // Not a `List`: on iOS, a row of a `List` never gets a drop.
            VStack(spacing: 0) {
                LazyVStack(alignment: .leading, spacing: 0) {
                    if !app.favourites.isEmpty {
                        section("Favourites", app.favourites, favourite: true)
                    }
                    section("Private", app.tree, favourite: false)
                    if app.loaded, app.tree.isEmpty {
                        EmptyMessage(text: "No pages yet")
                    }
                }
                end
            }
            .frame(minHeight: height)
            .padding(.leading, 16)
            .padding(.trailing, 8)
        }
        .onGeometryChange(for: CGFloat.self, of: \.size.height) { height = $0 }
    }

    /// The space below the last row. A drop here goes to the end of the top level.
    private var end: some View {
        Color.clear
            .frame(minHeight: Metrics.touch * 2)
            .contentShape(.rect)
            .onDrop(
                of: [.mindNote],
                delegate: RowDrop(
                    app: app, index: app.tree.count, favourite: false, height: .infinity,
                    drag: $drag))
    }

    @ViewBuilder
    private func section(_ name: String, _ rows: [SidebarRow], favourite: Bool) -> some View {
        Text(name)
            .uiFont(.small)
            .foregroundStyle(Color(Palette.secondary))
            .padding(.top, 24)
            .padding(.bottom, 4)
            .accessibilityAddTraits(.isHeader)
        ForEach(Array(rows.enumerated()), id: \.offset) { index, row in
            NoteRowView(app: app, row: row, index: index, favourite: favourite, drag: $drag)
                .id(RowPlace(favourite: favourite, index: index))
        }
    }
}

/// The identity of a row. A note can show in both sections, and two times in the favourites. With only
/// the index, a row of one section takes the place of a row of the other.
private struct RowPlace: Hashable {
    let favourite: Bool
    let index: Int
}

extension UTType {
    /// A note that the finger drags. Text from another app must not move a note.
    fileprivate static let mindNote = UTType(exportedAs: "com.thattechedguy.mind.note")
}

/// A drag of a row of the sidebar.
struct RowDrag {
    var note: UUID?
    /// True when the drag started in the favourites. A row does not drop in the other section.
    var favourite = false
    /// The row under the finger.
    var over: Int?
    /// What a drop does now, or `nil` when it moves nothing.
    var place: DropPlace?
}

private struct NoteRowView: View {
    let app: AppModel
    let row: SidebarRow
    let index: Int
    let favourite: Bool
    @Binding var drag: RowDrag
    @State private var height: CGFloat = Metrics.touch
    @State private var renames = false
    @State private var name = ""

    var body: some View {
        HStack(spacing: 0) {
            Button { app.open(row.note.id) } label: {
                NoteLabel(note: row.note)
                    .frame(maxWidth: .infinity, minHeight: Metrics.touch, alignment: .leading)
                    .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(isOpen ? .isSelected : [])
            if let open = row.open {
                IconButton(
                    open ? "chevron.down" : "chevron.right",
                    "\(open ? "Close" : "Open") \(row.note.title.orUntitled)"
                ) { toggle(open) }
                .buttonStyle(.plain)
            }
        }
        .padding(.leading, indent(Int(row.depth)))
        .background(background, in: .rect(cornerRadius: Metrics.radius))
        .overlay(alignment: .top) { if index == 0 { line(above: 0) } }
        .overlay(alignment: .bottom) { line(above: index + 1) }
        .opacity(drag.note == row.note.id && drag.place != nil ? 0.4 : 1)
        .onGeometryChange(for: CGFloat.self, of: \.size.height) { height = $0 }
        .contextMenu {
            Button("Rename", systemImage: "pencil") {
                name = row.note.title
                renames = true
            }
            .tint(nil)
            NoteCommands(app: app, note: row.note)
        }
        .onDrag {
            drag = RowDrag(note: row.note.id, favourite: favourite)
            let item = NSItemProvider()
            // `drag` has the note, thus the item needs no data.
            item.registerDataRepresentation(for: .mindNote, visibility: .ownProcess) { done in
                done(Data(), nil)
                return nil
            }
            return item
        }
        .onDrop(
            of: [.mindNote],
            delegate: RowDrop(
                app: app, index: index, favourite: favourite, height: height, drag: $drag))
        .alert("Rename", isPresented: $renames) {
            TextField("Untitled", text: $name)
            Button("Save") { app.rename(row.note.id, name) }
            Button("Cancel", role: .cancel) {}
        }
    }

    private var isOpen: Bool { app.place == .page(id: row.note.id) }

    private var background: Color {
        if place == .inside(row: UInt32(index)) { return Color(Palette.selection) }
        return isOpen ? Color(Palette.sidebarSelected) : .clear
    }

    /// What a drop in the section of the row does now.
    private var place: DropPlace? { drag.favourite == favourite ? drag.place : nil }

    /// The line of a drop above the row `below`.
    @ViewBuilder private func line(above below: Int) -> some View {
        if case .line(let row, let depth) = place, row == below {
            Color(Palette.accent)
                .frame(height: Metrics.dropLine)
                .padding(.leading, indent(Int(depth)))
        }
    }

    private func indent(_ depth: Int) -> CGFloat {
        // A level is wider than on the Mac, because the chevron is at the right end here.
        CGFloat(min(depth, Metrics.treeLevels)) * Metrics.treeIndent * 2
    }

    private func toggle(_ open: Bool) {
        let path =
            favourite ? \Preferences.openInFavourites : \Preferences.openInTree
        if open {
            app.preferences[keyPath: path].remove(row.note.id)
        } else {
            app.preferences[keyPath: path].insert(row.note.id)
        }
        app.showTree()
    }
}

/// The drop of a drag on the row `index`, or on the space below the last row.
private struct RowDrop: DropDelegate {
    let app: AppModel
    let index: Int
    let favourite: Bool
    let height: CGFloat
    @Binding var drag: RowDrag

    /// The place of the finger in heights of a row, from the top of the section.
    private func y(_ info: DropInfo) -> Float {
        let part = min(max(info.location.y / max(height, 1), 0), 0.99)
        return Float(index) + Float(part)
    }

    func validateDrop(info: DropInfo) -> Bool {
        drag.note != nil && drag.favourite == favourite
    }

    func dropUpdated(info: DropInfo) -> DropProposal? {
        guard let note = drag.note else { return nil }
        let y = y(info)
        let place =
            favourite
            ? app.store.favouriteDropPlace(
                id: note, open: Array(app.preferences.openInFavourites), y: y)
            : app.store.dropPlace(id: note, open: Array(app.preferences.openInTree), y: y)
        // A write to the state draws the list again, thus only a new place writes.
        if drag.over != index { drag.over = index }
        if drag.place != place { drag.place = place }
        return DropProposal(operation: place == nil ? .forbidden : .move)
    }

    func dropExited(info: DropInfo) {
        // The next row can get the finger before this one loses it.
        if drag.over == index { (drag.over, drag.place) = (nil, nil) }
    }

    func performDrop(info: DropInfo) -> Bool {
        guard let note = drag.note else { return false }
        app.move(note, to: y(info), favourite: favourite)
        drag = RowDrag()
        return true
    }
}
