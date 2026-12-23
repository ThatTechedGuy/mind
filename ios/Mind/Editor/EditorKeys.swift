//! What: This file is responsible for the keys and the taps of the editor.
//! Why: each of them is one action of the user, and the core has the rules of it.
//! How: each method gives the block, the selection, and the text to the core, and shows the change that
//! it returns. A tap gives the keyboard to the text under the finger, or opens the link there. While
//! blocks are selected, a tap selects the blocks up to the finger.

import MindCore
import UIKit

extension EditorController {
    func typed(in view: BlockTextView) {
        show(editor.typed(block: view.block, text: view.text, caret: view.range.upperBound))
        reveal(view)
    }

    func enter(in view: BlockTextView) {
        let range = view.range
        show(editor.enter(block: view.block, start: range.lowerBound, end: range.upperBound))
    }

    func backspaceAtStart(of view: BlockTextView) {
        show(editor.backspace(block: view.block))
    }

    func tab(in view: BlockTextView) {
        let change = editor.nextCell(block: view.block, back: false)
        // Outside of a table, Tab makes the block one level deeper.
        show(change.caret == nil ? editor.indent(block: view.block, back: false) : change)
    }

    func paste(_ text: String, in view: BlockTextView) {
        let range = view.range
        show(
            editor.paste(
                block: view.block, start: range.lowerBound, end: range.upperBound, text: text))
    }

    func selectionChanged(in view: BlockTextView) { updateBars() }

    func goToStart() { show(editor.goToStart(), focus: true) }

    func activate(_ view: BlockTextView) {
        take(view)
        view.selectedRange = NSRange(location: view.textStorage.length, length: 0)
    }

    func pick(_ kind: KindChoice) {
        guard let view = focused else { return }
        show(editor.pickSlash(block: view.block, caret: view.range.upperBound, kind: kind))
    }

    /// Shows the bars that fit the selection, and the slash menu while its "/" is before the caret.
    func updateBars() {
        guard let view = focused else {
            slashPanel.isHidden = true
            return
        }
        let range = view.range
        let kinds = editor.slashMenu(block: view.block, caret: range.upperBound)
        slashPanel.show(kinds)
        slashPanel.isHidden = kinds.isEmpty
        let style = editor.styleAt(
            block: view.block, start: range.lowerBound, end: range.upperBound)
        keyboardBar.show(style: style, inCell: row(of: view)?.isTableRow == true)
    }

    /// The row that has `view` in it.
    func row(of view: BlockTextView) -> Row? {
        table.indexPath(for: view).flatMap { editor.row(row: UInt32($0.row)) }
    }

    func openLink(_ address: String) {
        guard opensLink(address: address), let url = URL(string: address) else { return }
        UIApplication.shared.open(url)
    }

    @objc func tapped(_ tap: UITapGestureRecognizer) {
        let point = tap.location(in: table)
        guard let path = table.indexPathForRow(at: point) else {
            if selectionBar.isHidden { show(editor.goToEnd(), focus: true) }
            return
        }
        guard path.section == Self.rows, let cell = table.cellForRow(at: path) as? RowCell,
            let row = cell.row
        else { return }
        if !selectionBar.isHidden {
            select(row.id, extend: true)
            return
        }
        guard let text = cell.textView(at: tap.location(in: cell)) else { return }
        let place = tap.location(in: text)
        if let link = text.link(at: place) {
            openLink(link)
            return
        }
        let offset = text.offset(at: place)
        take(text)
        text.selectedRange = NSRange(location: Int(offset), length: 0)
        reveal(text)
    }
}

extension EditorController: UIGestureRecognizerDelegate {
    func gestureRecognizer(
        _ gesture: UIGestureRecognizer, shouldReceive touch: UITouch
    ) -> Bool {
        // A control has its own tap, and so has the text that the user edits.
        var view = touch.view
        while let next = view, next !== table {
            if next is UIControl || next is ArtifactPage { return false }
            if let text = next as? UITextView, text.isFirstResponder || !(text is BlockTextView) {
                return false
            }
            view = next.superview
        }
        return true
    }

    func gestureRecognizer(
        _ gesture: UIGestureRecognizer,
        shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer
    ) -> Bool { false }
}

extension Row {
    var isTableRow: Bool {
        if case .tableRow = kind { return true }
        return false
    }
}
