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
    /// The commands of a long press.
    var menu: ((Note) -> NoteCommands)?

    var body: some View {
        if !search.loaded {
            ProgressView().padding(Metrics.pageSide)
            Spacer()
        } else if search.rows.isEmpty {
            EmptyMessage(text: failure ?? empty)
            Spacer()
        } else if let selection {
            List(selection: selection) { rows }.noteListStyle()
        } else {
            List { rows }.noteListStyle()
        }
    }

    private var failure: String? {
        search.failure.map { "Mind could not load the notes.\n\($0)" }
    }

    @ViewBuilder private var rows: some View {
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
        if let failure { EmptyMessage(text: failure).listRowBackground(Color.clear) }
    }

    @ViewBuilder private func button(_ row: NoteRow) -> some View {
        if selection == nil {
            Button { open(row.note.id) } label: { label(row) }
                .buttonStyle(.plain)
                .contextMenu { menu?(row.note) }
        } else {
            // A button would take the tap that selects the row.
            label(row).accessibilityElement(children: .combine)
        }
    }

    private func label(_ row: NoteRow) -> some View {
        HStack {
            NoteLabel(note: row.note, highlights: row.highlights)
            Spacer(minLength: 8)
            if row.note.favourite {
                Image(systemName: "star.fill")
                    .uiFont(.small)
                    .foregroundStyle(Color(Palette.tertiary))
                    .accessibilityLabel("Favourite")
            }
            Text(row.edited).uiFont(.small).foregroundStyle(Color(Palette.secondary))
        }
        .frame(minHeight: 32)
        .contentShape(.rect)
    }
}

extension View {
    /// The look of a list of notes.
    func noteListStyle() -> some View {
        listStyle(.plain).scrollContentBackground(.hidden)
    }
}
