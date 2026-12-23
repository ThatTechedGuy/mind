//! What: This file is responsible for the editor in the SwiftUI screen of a page.
//! Why: the screens are SwiftUI, and only UIKit gives the control of the text and of the long list
//! that the editor needs.
//! How: a representable of `EditorController`. SwiftUI calls `updateUIViewController` when the title or
//! the icon changes in another place, such as in the sidebar.

import SwiftUI

struct PageView: UIViewControllerRepresentable {
    let app: AppModel
    let note: OpenNote

    func makeUIViewController(context: Context) -> EditorController {
        EditorController(app: app, note: note)
    }

    func updateUIViewController(_ controller: EditorController, context: Context) {
        // The update runs again when one of these changes.
        _ = (note.title, app.version)
        controller.showTitle()
    }
}
