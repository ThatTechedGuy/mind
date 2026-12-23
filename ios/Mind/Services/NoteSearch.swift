//! What: This file is responsible for the rows of a list of notes that loads in batches. The search
//! and the Library use it.
//! Why: a database can have 50,000 notes, and the list must show at once.
//! How: `load` starts a new search in the core and gets its first batch. The list asks for the next
//! batch when its last row comes on the screen. An answer to an old search is dropped. The old rows
//! stay until the new ones come, thus the list does not flash at each letter. After a change of a
//! note, the same query runs again and the list keeps its length, thus it does not jump.

import MindCore
import SwiftUI

@Observable
final class NoteSearch {
    private(set) var rows: [NoteRow] = []
    /// False until the first batch comes.
    private(set) var loaded = false
    /// Why the last load failed, or `nil`.
    private(set) var failure: String?
    @ObservationIgnored private var search: Search?
    @ObservationIgnored private var query: SearchQuery?
    @ObservationIgnored private var loading = false

    func load(_ query: SearchQuery, from store: Store) async {
        let length = query == self.query ? rows.count : 0
        (self.query, search) = (query, store.search(query: query))
        await add(to: [], length: length)
    }

    func more() async {
        guard !loading, loaded else { return }
        await add(to: rows, length: 0)
    }

    /// Adds the next batch to `rows`, and more of them up to `length` rows.
    private func add(to rows: [NoteRow], length: Int) async {
        guard let search else { return }
        loading = true
        var rows = rows
        do {
            repeat {
                let batch = try await search.nextBatch()
                guard self.search === search else { return }
                // A note that moved up in the order can come two times.
                let shown = Set(rows.map(\.note.id))
                rows += batch.filter { !shown.contains($0.note.id) }
                if batch.isEmpty { break }
            } while rows.count < length
            self.rows = rows
            failure = nil
        } catch {
            // A new letter cancels the search of the letters before it.
            guard self.search === search, !Task.isCancelled else { return }
            // The rows of another query do not belong to this one.
            if rows.isEmpty, length == 0 { self.rows = [] }
            failure = error.reason
        }
        loading = false
        loaded = true
    }

    /// The rows in their groups. A list with no groups has one group with no name.
    var groups: [(name: String?, rows: ArraySlice<NoteRow>)] {
        var groups: [(name: String?, rows: ArraySlice<NoteRow>)] = []
        var start = 0
        for index in rows.indices.dropFirst() where rows[index].group != rows[start].group {
            groups.append((rows[start].group, rows[start..<index]))
            start = index
        }
        if !rows.isEmpty {
            groups.append((rows[start].group, rows[start...]))
        }
        return groups
    }
}
