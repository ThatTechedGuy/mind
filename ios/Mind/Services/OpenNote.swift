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

    /// The number of saves. The page menu counts the words again after a save.
    private(set) var saves = 0

    /// The editor on the screen, which shows a change of the page menu.
    @ObservationIgnored weak var view: EditorController?
    @ObservationIgnored private unowned let app: AppModel
    @ObservationIgnored private var timer: Task<Void, Never>?
    @ObservationIgnored private var titleChanged = false
    @ObservationIgnored private var failed = false
    /// The number of pictures that load now.
    @ObservationIgnored private var pictures = 0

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

    /// Whether the app must keep the note, also when no screen shows it.
    var isBusy: Bool { pictures > 0 || editor.isUnsaved() }

    /// Saves the picture that `bytes` gives, and shows it in the block `block`. A photo can come from
    /// iCloud, thus the user can be in another note when it is here. A failure changes no block.
    func addPicture(to block: UUID, _ bytes: @escaping () async throws -> Data) {
        pictures += 1
        app.run("Mind could not add the picture") { [self] in
            defer {
                pictures -= 1
                app.saved(self)
            }
            let picture = try await app.pictures.add(try await bytes())
            if let view {
                view.act { $0.placePicture(block: block, picture: picture) }
            } else {
                _ = editor.placePicture(block: block, picture: picture)
                changed()
            }
        }
    }

    /// Saves the changes now. It returns when the database has them, or when the save failed.
    func save() async {
        // The user can type during the save, thus the next change sets this again.
        let newTitle = titleChanged
        titleChanged = false
        do {
            try await editor.save()
            failed = false
            saves += 1
            app.saved(self)
            if newTitle { app.titleSaved(of: self) }
        } catch {
            titleChanged = titleChanged || newTitle
            if !failed {
                Alert.show(error, title: "Mind could not save the note")
            }
            failed = true
            changed()
        }
    }
}
