//! What: This file is responsible for the sidebar: the search, the Library, the settings, the
//! favourites, and the tree of all the notes.
//! Why: the user finds and moves the notes here, as in the sidebar of the Mac app.
//! How: a list with one row for each note that shows. The core gives the rows. A tap opens a note, a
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

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Button { sheet = .settings } label: {
                    Text(app.name.isEmpty ? "Mind" : app.name)
                        .uiFont(.body, weight: .semibold)
                        .foregroundStyle(Color(Palette.primary))
                        .lineLimit(1)
                        .frame(minHeight: Metrics.touch)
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
        List {
            if !app.favourites.isEmpty {
                section("Favourites", app.favourites, favourite: true)
            }
            section("Private", app.tree, favourite: false)
            if app.loaded, app.tree.isEmpty {
                EmptyMessage(text: "No pages yet").sidebarRow()
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .environment(\.defaultMinListRowHeight, Metrics.touch)
    }

    private func section(_ name: String, _ rows: [SidebarRow], favourite: Bool) -> some View {
        Section {
            // A note can show two times in the favourites, thus its place is its identity there.
            ForEach(Array(rows.enumerated()), id: \.offset) { index, row in
                NoteRowView(
                    app: app, row: row, index: index, favourite: favourite, drag: $drag)
            }
        } header: {
            Text(name)
                .uiFont(.small)
                .foregroundStyle(Color(Palette.secondary))
                .padding(.top, 8)
                .sidebarRow()
        }
    }
}

extension View {
    /// Removes the insets, the line, and the background of a row of a list.
    fileprivate func sidebarRow() -> some View {
        listRowInsets(EdgeInsets(top: 0, leading: 16, bottom: 0, trailing: 8))
            .listRowSeparator(.hidden)
            .listRowBackground(Color.clear)
    }
}

/// A drag of a row of the sidebar.
struct RowDrag {
    var note: UUID?
    /// True when the drag started in the favourites. A row does not drop in the other section.
    var favourite = false
    /// The row under the finger, and what a drop there does.
    var row: Int?
    var mark = DropMark.none

    enum DropMark: Equatable {
        case none
        /// The drop goes into the note of the row.
        case inside
        /// The drop goes above or below the row, at this depth.
        case line(above: Bool, depth: Int)
    }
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
                IconButton(open ? "chevron.down" : "chevron.right", open ? "Close" : "Open") {
                    toggle(open)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(
                    "\(open ? "Close" : "Open") \(row.note.title.isEmpty ? "Untitled" : row.note.title)")
            }
        }
        .padding(.leading, indent(Int(row.depth)))
        .background(background, in: .rect(cornerRadius: Metrics.radius))
        .overlay(alignment: lineAbove ? .top : .bottom) { line }
        .opacity(drag.note == row.note.id && drag.row != nil ? 0.4 : 1)
        .onGeometryChange(for: CGFloat.self, of: \.size.height) { height = $0 }
        .contextMenu {
            Button("Rename", systemImage: "pencil") {
                name = row.note.title
                renames = true
            }
            NoteCommands(app: app, note: row.note)
        }
        .onDrag {
            drag = RowDrag(note: row.note.id, favourite: favourite)
            return NSItemProvider(object: row.note.id.uuidString as NSString)
        }
        .onDrop(of: [.text], delegate: RowDrop(row: self, height: height))
        .alert("Rename", isPresented: $renames) {
            TextField("Untitled", text: $name)
            Button("Save") { app.rename(row.note.id, name) }
            Button("Cancel", role: .cancel) {}
        }
        .sidebarRow()
    }

    private var isOpen: Bool { app.place == .page(id: row.note.id) }

    private var background: Color {
        if isTarget, drag.mark == .inside { return Color(Palette.selection) }
        return isOpen ? Color(Palette.sidebarSelected) : .clear
    }

    private var isTarget: Bool { drag.row == index && drag.favourite == favourite }

    private var lineAbove: Bool {
        if case .line(let above, _) = drag.mark { return above }
        return false
    }

    @ViewBuilder private var line: some View {
        if isTarget, case .line(_, let depth) = drag.mark {
            Color(Palette.accent)
                .frame(height: Metrics.dropLine)
                .padding(.leading, indent(depth))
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

    /// The drop of a drag on this row.
    struct RowDrop: DropDelegate {
        let row: NoteRowView
        let height: CGFloat

        /// The place of the finger in heights of a row, from the top of the section.
        private func place(_ info: DropInfo) -> Float {
            let part = min(max(info.location.y / max(height, 1), 0), 0.99)
            return Float(row.index) + Float(part)
        }

        func validateDrop(info: DropInfo) -> Bool {
            row.drag.note != nil && row.drag.favourite == row.favourite
        }

        func dropUpdated(info: DropInfo) -> DropProposal? {
            let y = place(info)
            let mark = mark(at: y)
            let target = mark == .none ? nil : row.index
            // A write to the state draws the list again, thus only a new place writes.
            if row.drag.row != target || row.drag.mark != mark {
                row.drag.row = target
                row.drag.mark = mark
            }
            return DropProposal(operation: mark == .none ? .forbidden : .move)
        }

        private func mark(at y: Float) -> RowDrag.DropMark {
            guard let note = row.drag.note else { return .none }
            let above = y - Float(row.index) < 0.5
            if row.favourite { return .line(above: above, depth: 0) }
            let open = Array(row.app.preferences.openInTree)
            guard row.app.store.canMove(id: note, open: open, y: y) else { return .none }
            guard let depth = row.app.store.dropDepth(open: open, y: y) else { return .inside }
            return .line(above: above, depth: Int(depth))
        }

        func dropExited(info: DropInfo) {
            if row.isTarget { row.drag.row = nil }
        }

        func performDrop(info: DropInfo) -> Bool {
            guard let note = row.drag.note else { return false }
            row.app.move(note, to: place(info), favourite: row.favourite)
            row.drag = RowDrag()
            return true
        }
    }
}
