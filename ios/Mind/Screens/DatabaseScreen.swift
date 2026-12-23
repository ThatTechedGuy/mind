//! What: This file is responsible for the page of a database. It shows the title and the rows.
//! Why: the text of a database does not show on the Mac, thus the user must not type here. The
//! sidebar does not show the rows, thus the user needs a list to open them.
//! How: each row is a note, and a tap opens it. The fields do not show, and the app does not change
//! them.
//! shortcut: no table, board, or fields, until part 12b of Slice 12 adds them.

import MindCore
import SwiftUI

struct DatabaseScreen: View {
    let app: AppModel
    let database: Note

    var body: some View {
        // The rows change with the tree, also when the database itself does not.
        let _ = app.version
        let rows = app.store.databaseRows(id: database.id)
        List {
            Text(database.title.orUntitled)
                .uiFont(.heading, weight: .bold)
                .foregroundStyle(
                    Color(database.title.isEmpty ? Palette.tertiary : Palette.primary))
                .accessibilityAddTraits(.isHeader)
                .listRowSeparator(.hidden)
                .listRowBackground(Color.clear)
            ForEach(rows, id: \.id) { row in
                Button { app.open(row.id) } label: {
                    NoteLabel(note: row)
                        .frame(maxWidth: .infinity, minHeight: 32, alignment: .leading)
                        .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .contextMenu { NoteCommands(app: app, note: row) }
            }
            .listRowBackground(Color.clear)
            .listRowSeparatorTint(Color(Palette.divider))
            if rows.isEmpty {
                EmptyMessage(text: "No rows yet")
                    .listRowSeparator(.hidden)
                    .listRowBackground(Color.clear)
            }
        }
        .noteListStyle()
    }
}
