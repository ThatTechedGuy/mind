//! What: This file is responsible for the list of the notes that a search found.
//! Why: the search and the Library show the same rows, groups, and messages.
//! How: a list with a section for each group. The last row asks for the next batch. With `selection`,
//! the user can select many rows.

import MindCore
import SwiftUI

struct NoteList: View {
    let search: NoteSearch
    /// The message of a list with no rows.
    let empty: String
    var selection: Binding<Set<UUID>>?
    let open: (UUID) -> Void
    let menu: (Note) -> NoteCommands

    var body: some View {
        if let failure = search.failure {
            EmptyMessage(text: "Mind could not load the notes.\n\(failure)")
            Spacer()
        } else if !search.loaded {
            ProgressView().padding(Metrics.pageSide)
            Spacer()
        } else if search.rows.isEmpty {
            EmptyMessage(text: empty)
            Spacer()
        } else if let selection {
            List(selection: selection) { rows }.noteListStyle()
        } else {
            List { rows }.noteListStyle()
        }
    }

    private var rows: some View {
        ForEach(search.groups, id: \.name) { group in
            Section {
                ForEach(group.rows, id: \.note.id) { row in
                    button(row)
                        .onAppear {
                            if row.note.id == search.rows.last?.note.id {
                                Task { await search.more() }
                            }
                        }
                }
            } header: {
                if let name = group.name {
                    Text(name).uiFont(.small).foregroundStyle(Color(Palette.secondary))
                }
            }
            .listRowBackground(Color.clear)
            .listRowSeparatorTint(Color(Palette.divider))
        }
    }

    private func button(_ row: NoteRow) -> some View {
        Button { open(row.note.id) } label: {
            HStack {
                NoteLabel(note: row.note, highlights: row.highlights)
                Spacer(minLength: 8)
                if row.note.favourite {
                    Image(systemName: "star.fill")
                        .foregroundStyle(Color(Palette.tertiary))
                        .accessibilityLabel("Favourite")
                }
                Text(row.edited).uiFont(.small).foregroundStyle(Color(Palette.secondary))
            }
            .frame(minHeight: 32)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .contextMenu { menu(row.note) }
    }
}

extension View {
    fileprivate func noteListStyle() -> some View {
        listStyle(.plain).scrollContentBackground(.hidden)
    }
}
