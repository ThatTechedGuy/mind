//! What: This file is responsible for the rows of a list of notes that loads in batches. The search
//! and the Library use it.
//! Why: a database can have 50,000 notes, and the list must show at once.
//! How: `load` starts a new search in the core and gets its first batch. The list asks for the next
//! batch when its last row comes on the screen. An answer to an old search is dropped. The old rows
//! stay until the new ones come, thus the list does not flash at each letter.

import MindCore
import SwiftUI

@Observable
final class NoteSearch {
    private(set) var rows: [NoteRow] = []
    /// Whether the rows show in groups, such as "Today".
    private(set) var grouped = false
    /// False until the first batch comes.
    private(set) var loaded = false
    /// Why the last load failed, or `nil`.
    private(set) var failure: String?
    @ObservationIgnored private var search: Search?
    @ObservationIgnored private var loading = false

    func load(_ query: SearchQuery, from store: Store) async {
        let search = store.search(query: query)
        self.search = search
        await add(to: [])
    }

    func more() async {
        guard !loading, loaded else { return }
        await add(to: rows)
    }

    private func add(to old: [NoteRow]) async {
        guard let search else { return }
        loading = true
        do {
            let batch = try await search.nextBatch()
            guard self.search === search else { return }
            rows = old + batch
            grouped = search.grouped()
            failure = nil
        } catch {
            guard self.search === search else { return }
            if case .database(let message) = error as? MindError { failure = message }
        }
        loading = false
        loaded = true
    }

    /// The rows in their groups. A list with no groups has one group with no name.
    var groups: [(name: String?, rows: ArraySlice<NoteRow>)] {
        guard grouped else { return [(nil, rows[...])] }
        var groups: [(name: String?, rows: ArraySlice<NoteRow>)] = []
        var start = 0
        for index in rows.indices.dropFirst() where rows[index].recency != rows[start].recency {
            groups.append((rows[start].recency.name, rows[start..<index]))
            start = index
        }
        if !rows.isEmpty {
            groups.append((rows[start].recency.name, rows[start...]))
        }
        return groups
    }
}

extension RecencyGroup {
    fileprivate var name: String {
        switch self {
        case .today: "Today"
        case .yesterday: "Yesterday"
        case .pastWeek: "Past week"
        case .pastMonth: "Past 30 days"
        case .older: "Older"
        }
    }
}
