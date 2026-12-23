//! What: This file is responsible for the icon and the title of a note in a list.
//! Why: the sidebar, the Library, and the search show a note in the same way.
//! How: a note with no icon shows a page or a table, and a note with no title shows "Untitled" in a paler
//! colour. The search gives the parts of the title to show in bold.

import MindCore
import SwiftUI

extension String {
    /// This title, or "Untitled" when it is empty.
    var orUntitled: String { isEmpty ? "Untitled" : self }
}

struct NoteLabel: View {
    let note: Note
    var highlights: [TextRange] = []

    var body: some View {
        HStack(spacing: 8) {
            Group {
                if let icon = note.icon {
                    Text(icon)
                } else {
                    Image(systemName: note.database ? "tablecells" : "doc.text")
                        .foregroundStyle(Color(Palette.secondary))
                }
            }
            .uiFont(.body)
            .frame(minWidth: 24)
            .accessibilityHidden(true)
            Text(note.title.isEmpty ? "Untitled" : bold)
                .foregroundStyle(Color(note.title.isEmpty ? Palette.secondary : Palette.primary))
                .uiFont(.body)
                .lineLimit(1)
        }
    }

    /// The title with the highlights in bold. The core gives them in bytes of UTF-8.
    private var bold: AttributedString {
        var title = AttributedString()
        var done = note.title.utf8.startIndex
        for range in highlights {
            let start = note.title.utf8.index(note.title.startIndex, offsetBy: Int(range.start))
            let end = note.title.utf8.index(note.title.startIndex, offsetBy: Int(range.end))
            title += AttributedString(note.title[done..<start])
            var part = AttributedString(note.title[start..<end])
            part.inlinePresentationIntent = .stronglyEmphasized
            title += part
            done = end
        }
        title += AttributedString(note.title[done...])
        return title
    }
}
