//! What: This file is responsible for the title of the open note, and its icon above it.
//! Why: the title is not a block: it belongs to the note, and lists show it.
//! How: a text view that grows with its text. Return goes to the first block of the note. The open
//! note saves the title.

import MindCore
import UIKit

final class TitleCell: UITableViewCell, UITextViewDelegate {
    private let icon = UILabel()
    private let title = UITextView()
    private let placeholder = UILabel()
    private weak var editor: EditorController?
    private var note: OpenNote?

    override init(style: UITableViewCell.CellStyle, reuseIdentifier: String?) {
        super.init(style: style, reuseIdentifier: reuseIdentifier)
        backgroundColor = .clear
        selectionStyle = .none
        title.isScrollEnabled = false
        title.backgroundColor = .clear
        title.textContainerInset = .zero
        title.textContainer.lineFragmentPadding = 0
        title.returnKeyType = .next
        title.delegate = self
        title.accessibilityLabel = "Title"
        title.accessibilityIdentifier = "title"
        placeholder.text = "Untitled"
        placeholder.textColor = Palette.tertiary
        placeholder.isAccessibilityElement = false
        icon.accessibilityLabel = "Icon"
        let stack = UIStackView(arrangedSubviews: [icon, title])
        stack.axis = .vertical
        stack.alignment = .fill
        stack.spacing = 8
        let side = Metrics.pageSide
        contentView.fill(with: stack, insets: .init(top: 20, left: side, bottom: 12, right: side))
        placeholder.translatesAutoresizingMaskIntoConstraints = false
        contentView.addSubview(placeholder)
        NSLayoutConstraint.activate([
            placeholder.leadingAnchor.constraint(equalTo: title.leadingAnchor),
            placeholder.topAnchor.constraint(equalTo: title.topAnchor),
        ])
    }

    @available(*, unavailable) required init?(coder: NSCoder) { nil }

    func show(_ note: OpenNote, icon symbol: String?, editor: EditorController) {
        (self.note, self.editor) = (note, editor)
        let look = TextLook.title
        icon.isHidden = symbol == nil
        icon.text = symbol
        icon.font = .systemFont(ofSize: Metrics.scaled(48))
        placeholder.font = look.font
        if title.text != note.title || title.font != look.font {
            title.attributedText = NSAttributedString(
                string: note.title, attributes: look.attributes)
        }
        title.typingAttributes = look.attributes
        placeholder.isHidden = !note.title.isEmpty
    }

    /// Gives the title the keyboard.
    func focus() { title.becomeFirstResponder() }

    func textView(
        _ textView: UITextView, shouldChangeTextIn range: NSRange, replacementText text: String
    ) -> Bool {
        guard text.contains(where: \.isNewline) else { return true }
        if text == "\n" {
            editor?.goToStart()
        } else {
            // A paste of many lines becomes one line.
            textView.insertText(text.split(whereSeparator: \.isNewline).joined(separator: " "))
        }
        return false
    }

    func textViewDidChange(_ textView: UITextView) {
        placeholder.isHidden = !textView.text.isEmpty
        note?.title = textView.text
        let height = textView.sizeThatFits(CGSize(width: textView.bounds.width, height: .infinity))
        if abs(height.height - textView.bounds.height) > 1 { editor?.heightChanged() }
    }
}
