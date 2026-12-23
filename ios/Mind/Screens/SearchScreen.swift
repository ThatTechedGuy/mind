//! What: This file is responsible for the search: a field, and the notes whose title matches.
//! Why: with many notes, a few letters are faster than the tree.
//! How: each letter starts a new search in the core. With no text, the list has the last notes that
//! the user worked with. Return opens the first note, as Enter does on the Mac.

import MindCore
import SwiftUI

struct SearchScreen: View {
    let app: AppModel
    @Environment(\.dismiss) private var dismiss
    @State private var search = NoteSearch()
    @State private var text = ""
    @FocusState private var focused: Bool

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                Image(systemName: "magnifyingglass")
                    .foregroundStyle(Color(Palette.secondary))
                    .accessibilityHidden(true)
                TextField("Search pages", text: $text)
                    .uiFont(.body)
                    .focused($focused)
                    .submitLabel(.go)
                    .autocorrectionDisabled()
                    .onSubmit(openFirst)
                Button("Cancel") { dismiss() }
                    .uiFont(.body)
                    .frame(minHeight: Metrics.touch)
            }
            .padding(.horizontal, 16)
            .padding(.top, 8)
            Color(Palette.divider).frame(height: 1)
            NoteList(
                search: search,
                empty: text.isEmpty ? "No pages yet" : "No pages match “\(text)”",
                open: open)
        }
        .background(Color(Palette.page))
        .onAppear { focused = true }
        .task(id: text) { await search.load(query, from: app.store) }
    }

    private var query: SearchQuery {
        SearchQuery(text: text, order: .bestMatch, date: nil, favouritesOnly: false)
    }

    /// The list can still show the notes of fewer letters, thus Return asks the core again.
    private func openFirst() {
        app.run("Mind could not search the notes") {
            let rows = try await app.store.search(query: query).nextBatch()
            if let first = rows.first { open(first.note.id) }
        }
    }

    private func open(_ id: UUID) {
        dismiss()
        app.open(id)
    }
}
