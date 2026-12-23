//! What: This file is responsible for the state that the screens share. It has the place that shows,
//! the sidebar, the open notes, and the Undo bar.
//! Why: a screen asks for a change, and all the screens show it. One owner keeps them the same.
//! How: `AppModel` is an observable object. It calls the store and never waits for it: each change
//! runs in a task, and a failure shows an alert. The rows of the sidebar come from the store after
//! each change. An open note stays here while a view shows it or while it has unsaved text.

import MindCore
import SwiftUI

// The Rust objects have a lock inside, thus each thread can call them.
extension Store: @retroactive @unchecked Sendable {}
extension Search: @retroactive @unchecked Sendable {}
extension Editor: @retroactive @unchecked Sendable {}

@Observable
final class AppModel {
    let store: Store
    let pictures: Pictures
    let preferences = Preferences()
    private let visits = Visits()

    /// The place that shows.
    private(set) var place: Place = .library
    /// The open note of `place`, or `nil` while it loads and on the Library.
    private(set) var note: OpenNote?
    var showsSidebar = true {
        didSet { if showsSidebar { loadTitles() } }
    }
    /// The text of the Undo bar, or `nil` when it does not show.
    private(set) var undoText: String?

    private(set) var tree: [SidebarRow] = []
    private(set) var favourites: [SidebarRow] = []
    /// False until the first load of the tree ends.
    private(set) var loaded = false
    /// Changes when the notes changed, thus a list of notes loads again.
    private(set) var version = 0
    private(set) var name = ""

    /// The open notes by id. `place` shows one, and the others have text that is not saved.
    private var notes: [UUID: OpenNote] = [:]
    private var undoTimer: Task<Void, Never>?
    /// True while the database has a new title that the tree does not show.
    private var hasNewTitle = false

    init(store: Store) {
        self.store = store
        pictures = Pictures(store: store)
        visits.visit(place: .library)
        run("Mind could not load the notes") { [self] in
            try await store.loadLibrary()
            showTree()
            name = try await store.myName()
        }
    }

    /// Runs `work`, and shows an alert with `title` when it fails.
    func run(_ title: String, _ work: @escaping () async throws -> Void) {
        Task {
            do {
                try await work()
            } catch {
                Alert.show(error, title: title)
            }
        }
    }

    /// Reads the rows of the sidebar again after a change of the notes.
    func showTree() {
        loaded = true
        tree = store.treeRows(open: Array(preferences.openInTree))
        favourites = store.favouriteRows(open: Array(preferences.openInFavourites))
        version += 1
        // A later change can make the last move impossible to take back.
        if !store.canUndoStep() { undoText = nil }
    }

    // MARK: Places

    func open(_ id: UUID) {
        go(to: .page(id: id))
    }

    func openLibrary() {
        go(to: .library)
    }

    private func go(to place: Place) {
        visits.visit(place: place)
        show(place)
        showsSidebar = false
    }

    func canGo(forward: Bool) -> Bool {
        _ = place
        return visits.canGo(forward: forward)
    }

    func step(forward: Bool) {
        if let place = visits.go(forward: forward) {
            show(place)
        }
    }

    private func show(_ new: Place) {
        let old = note
        place = new
        note = nil
        Task {
            await old?.save()
            loadTitles()
        }
        guard case .page(let id) = new else { return }
        if store.note(id: id)?.database == true {
            // A database has no text, thus no screen keeps its editor. The call makes it one of the
            // last opened pages. The screen shows the database also when this write fails.
            run("Mind could not save the time of the last open") { _ = try await self.store.openNote(id: id) }
            return
        }
        if let open = notes[id] {
            note = open
            return
        }
        Task {
            do {
                let open = OpenNote(id: id, editor: try await store.openNote(id: id), app: self)
                guard place == new, note == nil else { return }
                notes[id] = open
                note = open
            } catch {
                guard place == new else { return }
                Alert.show(error, title: "Mind could not open the note")
                go(to: .library)
            }
        }
    }

    /// The database has a change of `note`. The app forgets a note that no screen shows, when it has
    /// nothing more to save.
    func saved(_ note: OpenNote) {
        if self.note !== note, notes[note.id] === note, !note.isBusy {
            notes[note.id] = nil
        }
    }

    /// Saves the open notes when the app leaves the screen. iOS gives the app some seconds for it.
    func saveInBackground() {
        let application = UIApplication.shared
        var task = UIBackgroundTaskIdentifier.invalid
        let end = { @MainActor @Sendable in
            application.endBackgroundTask(task)
            task = .invalid
        }
        task = application.beginBackgroundTask(expirationHandler: end)
        Task {
            for note in notes.values {
                await note.save()
            }
            end()
        }
    }

    // MARK: Changes of the notes

    func create(inside parent: UUID? = nil) {
        run("Mind could not make a note") { [self] in
            let note = try await store.create(parent: parent)
            if let parent {
                preferences.openInTree.insert(parent)
            }
            showTree()
            open(note.id)
        }
    }

    func duplicate(_ id: UUID) {
        run("Mind could not copy the note") { [self] in
            await notes[id]?.save()
            let copy = try await store.duplicate(id: id)
            showTree()
            open(copy.id)
        }
    }

    func rename(_ id: UUID, _ title: String) {
        if let note = notes[id] {
            note.title = title
            return
        }
        run("Mind could not rename the note") { [self] in
            try await store.rename(id: id, title: title)
            showTree()
        }
    }

    func setIcon(_ id: UUID, _ icon: String?) {
        run("Mind could not change the icon") { [self] in
            try await store.setIcon(id: id, icon: icon)
            showTree()
        }
    }

    func setFavourite(_ ids: [UUID], _ favourite: Bool) {
        run("Mind could not change the favourites") { [self] in
            try await store.setFavourites(ids: ids, favourite: favourite)
            showTree()
        }
    }

    func trash(_ ids: [UUID]) {
        run("Mind could not move the note to the Trash") { [self] in
            // The text of an open note goes with it.
            for id in ids {
                await notes[id]?.save()
            }
            let gone = try await store.trash(ids: ids)
            // The Library comes first, thus Back cannot go to a note in the Trash.
            if case .page(let id) = place, gone.contains(id) {
                go(to: .library)
            }
            visits.remove(gone: gone)
            showTree()
            offerUndo(ids.count == 1 ? "Moved to Trash" : "Moved \(ids.count) notes to Trash")
        }
    }

    func move(_ id: UUID, to y: Float, favourite: Bool) {
        run("Mind could not move the note") { [self] in
            // After a failure, the rows show the old places again.
            defer { showTree() }
            let moved =
                favourite
                ? try await store.moveFavourite(
                    id: id, open: Array(preferences.openInFavourites), y: y)
                : try await store.moveNote(id: id, open: Array(preferences.openInTree), y: y)
            guard moved else { return }
            // The notes above it open, thus the user sees where it went.
            if !favourite { preferences.openInTree.formUnion(store.path(id: id).dropLast().map(\.id)) }
            offerUndo("Moved")
        }
    }

    func setName(_ name: String) {
        run("Mind could not save your name") { [self] in
            try await store.setMyName(name: name)
            self.name = name
        }
    }

    /// The database has a new title of `note`. With 50,000 notes, a load of the tree at each letter is
    /// slow, thus it waits while only the page shows the title.
    func titleSaved(of note: OpenNote) {
        hasNewTitle = true
        if showsSidebar || self.note !== note { loadTitles() }
    }

    private func loadTitles() {
        guard hasNewTitle else { return }
        hasNewTitle = false
        run("Mind could not load the notes") { [self] in
            try await store.loadLibrary()
            showTree()
        }
    }

    // MARK: Undo

    private func offerUndo(_ text: String) {
        undoText = text
        undoTimer?.cancel()
        undoTimer = Task {
            // VoiceOver needs time to come to the button.
            try? await Task.sleep(for: .seconds(UIAccessibility.isVoiceOverRunning ? 30 : 8))
            if !Task.isCancelled { undoText = nil }
        }
    }

    func undo() {
        undoTimer?.cancel()
        let text = undoText
        undoText = nil
        Task {
            do {
                try await store.undoStep()
                showTree()
            } catch {
                Alert.show(error, title: "Mind could not undo the last step")
                // Undo is the only way back from the Trash, thus the bar shows again.
                if let text { offerUndo(text) }
            }
        }
    }
}
