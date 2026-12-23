//! What: This file is responsible for the Library: the list of all the notes, with its order and its
//! filters.
//! Why: the user finds an old note by its date, and changes many notes in one step.
//! How: a menu has the order, the date, and the favourites, and each choice starts a new search in
//! the core. "Select" lets the user pick many notes, and the bar below the list then has their
//! commands.

import MindCore
import SwiftUI

struct LibraryScreen: View {
    let app: AppModel
    @State private var search = NoteSearch()
    @State private var query = SearchQuery(
        text: "", order: .bestMatch, date: nil, favouritesOnly: false)
    @State private var selected: Set<UUID> = []
    @State private var selects = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 0) {
                Text("Library")
                    .uiFont(.heading, weight: .bold)
                    .foregroundStyle(Color(Palette.primary))
                    .lineLimit(1)
                    .minimumScaleFactor(0.5)
                    .accessibilityAddTraits(.isHeader)
                Spacer()
                filters
                Button(selects ? "Done" : "Select") { setSelects(!selects) }
                    .uiFont(.body)
                    .frame(minWidth: Metrics.touch, minHeight: Metrics.touch)
            }
            .padding(.horizontal, 16)
            NoteList(
                search: search,
                empty: query.date == nil && !query.favouritesOnly
                    ? "No pages yet" : "No pages match the filters",
                selection: selects ? $selected : nil,
                open: app.open,
                menu: { NoteCommands(app: app, note: $0) }
            )
            .environment(\.editMode, .constant(selects ? .active : .inactive))
            if selects { commands }
        }
        .task(id: Load(query: query, version: app.version)) {
            await search.load(query, from: app.store)
        }
    }

    /// A change of the notes or of the query loads the list again.
    private struct Load: Equatable {
        let query: SearchQuery
        let version: Int
    }

    private var filters: some View {
        Menu {
            Picker("Order", selection: $query.order) {
                Text("Recent").tag(SearchOrder.bestMatch)
                Text("Title A → Z").tag(SearchOrder.titleAscending)
                Text("Title Z → A").tag(SearchOrder.titleDescending)
                Text("Last edited").tag(SearchOrder.editedNewest)
                Text("First edited").tag(SearchOrder.editedOldest)
                Text("Newest").tag(SearchOrder.createdNewest)
                Text("Oldest").tag(SearchOrder.createdOldest)
            }
            Picker("Date", selection: $query.date) {
                Text("Any date").tag(DateFilter?.none)
                Text("Today").tag(DateFilter?.some(.today))
                Text("Last 7 days").tag(DateFilter?.some(.lastWeek))
                Text("Last 30 days").tag(DateFilter?.some(.lastMonth))
            }
            Toggle("Only favourites", isOn: $query.favouritesOnly)
        } label: {
            IconFace(icon: "line.3.horizontal.decrease")
        }
        .accessibilityLabel("Order and filters")
    }

    private var commands: some View {
        HStack {
            Button("Add to favourites") {
                app.setFavourite(Array(selected), true)
                setSelects(false)
            }
            Spacer()
            Button("Move to Trash", role: .destructive) {
                app.trash(Array(selected))
                setSelects(false)
            }
        }
        .uiFont(.body)
        .disabled(selected.isEmpty)
        .padding(.horizontal, 16)
        .frame(minHeight: Metrics.touch)
    }

    private func setSelects(_ new: Bool) {
        selects = new
        selected = []
    }
}
