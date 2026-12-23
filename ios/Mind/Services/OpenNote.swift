//! What: This file is responsible for an open note. It keeps the editor of the core, and saves the
//! changes.
//! Why: Mind saves each change within 1 second, but it does not write at each key. A failed save must
//! not lose text.
//! How: the first change after a save starts a timer of 300 ms, as on the Mac. After a failure, the
//! core keeps the changes, the user sees one alert, and the note tries again each 5 seconds.

import MindCore
import SwiftUI

@Observable
final class OpenNote {
    let id: UUID
    let editor: Editor
    /// The title. Empty means "Untitled".
    var title: String {
        didSet {
            guard title != oldValue else { return }
            editor.setTitle(title: title)
            titleChanged = true
            changed()
        }
    }

    /// The editor on the screen, which shows a change of the page menu.
    @ObservationIgnored weak var view: EditorController?
    @ObservationIgnored private unowned let app: AppModel
    @ObservationIgnored private var timer: Task<Void, Never>?
    @ObservationIgnored private var titleChanged = false
    @ObservationIgnored private var failed = false

    init(id: UUID, editor: Editor, app: AppModel) {
        self.id = id
        self.editor = editor
        self.app = app
        title = editor.title()
    }

    /// Starts the timer of the next save, when no timer runs.
    func changed() {
        guard timer == nil else { return }
        // The task holds the note, thus a closed note stays until its text is saved.
        timer = Task {
            try? await Task.sleep(for: failed ? .seconds(5) : .milliseconds(300))
            timer = nil
            await save()
        }
    }

    /// Saves the changes now. It returns when the database has them, or when the save failed.
    func save() async {
        do {
            try await editor.save()
            failed = false
            app.saved(self)
            if titleChanged {
                titleChanged = false
                try await app.titlesChanged()
            }
        } catch {
            if !failed {
                app.show(error, title: "Mind could not save the note")
            }
            failed = true
            changed()
        }
    }
}
