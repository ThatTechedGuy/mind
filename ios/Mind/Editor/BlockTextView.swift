//! What: This file is responsible for the text view of one block or one cell. It gives the typed text
//! and the special keys to the editor.
//! Why: iOS gives the caret, the selection, the keyboard, autocorrect, and dictation only to a real
//! text view. The core must decide what Enter, Backspace, and paste do.
//! How: a `UITextView` with no scroll of its own. Only the view that the user edits takes touches,
//! thus in all the others a tap goes to the list and a long press opens the menu of the block. iOS
//! changes the text of the view, and `typed` then gives the new text to the core. Enter, Backspace at
//! the start, Tab, and paste do not change the view: they go to the core. The view draws the text of
//! the core, but never while an input method composes.

import MindCore
import UIKit

final class BlockTextView: UITextView, UITextViewDelegate {
    private(set) var block = UUID()
    private var look = TextLook()
    private var shown = RichText(text: "", styles: [], code: [])
    /// The size of the letters, which changes with the text size of iOS.
    private var shownSize: CGFloat = 0
    private weak var host: EditorController?

    init(host: EditorController?) {
        self.host = host
        super.init(frame: .zero, textContainer: nil)
        translatesAutoresizingMaskIntoConstraints = false
        isScrollEnabled = false
        isUserInteractionEnabled = false
        backgroundColor = .clear
        textContainerInset = .zero
        textContainer.lineFragmentPadding = 0
        // "--" and "``" are parts of shortcuts, thus iOS must not change them.
        smartDashesType = .no
        smartQuotesType = .no
        // A guess of iOS is not text of the note.
        inlinePredictionType = .no
        // Writing Tools changes many places at once, and the links between them would go.
        writingToolsBehavior = .none
        delegate = self
        accessibilityIdentifier = "block"
        setContentCompressionResistancePriority(.required, for: .vertical)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { nil }

    /// Shows `text` of block `block`. `name` is the kind of the block for VoiceOver.
    func show(_ text: RichText, of block: UUID, look: TextLook, name: String) {
        let font = look.font.pointSize
        let same = self.block == block && self.look == look && shown == text && shownSize == font
        accessibilityLabel = name
        if same, self.text == text.text { return }
        // An input method would lose its text.
        guard markedTextRange == nil else { return }
        (self.block, self.look, shown, shownSize) = (block, look, text, font)
        autocorrectionType = look.mono ? .no : .default
        spellCheckingType = look.mono ? .no : .default
        autocapitalizationType = look.mono ? .none : .sentences
        let styled = look.styled(text)
        if self.text == text.text, !text.text.isEmpty {
            // Only the styles changed, thus the caret stays.
            textStorage.setAttributedString(styled, keeping: self)
        } else {
            attributedText = styled
        }
        typingAttributes = look.attributes
    }

    /// The caret or the selection, in UTF-16.
    var range: Range<UInt32> {
        UInt32(selectedRange.location)..<UInt32(NSMaxRange(selectedRange))
    }

    /// The link at `point` that the app opens, or `nil`.
    func link(at point: CGPoint) -> String? {
        guard let position = characterRange(at: point) else { return nil }
        let offset = self.offset(from: beginningOfDocument, to: position.start)
        guard offset < textStorage.length else { return nil }
        // A tap in the space after the last letter of a line is not on the link.
        guard firstRect(for: position).insetBy(dx: -4, dy: -4).contains(point) else { return nil }
        let link = textStorage.attribute(.mindLink, at: offset, effectiveRange: nil) as? String
        // shortcut: a tap on a link to a page puts the caret there, until part 12b opens the page.
        return link.flatMap { opensLink(address: $0) ? $0 : nil }
    }

    /// The links in the text that the app opens, with their addresses.
    var links: [(text: String, address: String)] {
        var links: [(String, String)] = []
        textStorage.enumerateAttribute(
            .mindLink, in: NSRange(location: 0, length: textStorage.length)
        ) { address, range, _ in
            guard let address = address as? String, opensLink(address: address) else { return }
            links.append((textStorage.attributedSubstring(from: range).string, address))
        }
        return links
    }

    /// The offset of the letter nearest to `point`.
    func offset(at point: CGPoint) -> UInt32 {
        guard let position = closestPosition(to: point) else { return 0 }
        return UInt32(offset(from: beginningOfDocument, to: position))
    }

    // MARK: Keys

    // The core has the undo, and the bar above the keyboard has its buttons.
    override var undoManager: UndoManager? { nil }

    override func deleteBackward() {
        if selectedRange == NSRange(location: 0, length: 0), markedTextRange == nil {
            host?.backspaceAtStart(of: self)
        } else {
            super.deleteBackward()
        }
    }

    override func paste(_ sender: Any?) {
        if let text = UIPasteboard.general.string {
            host?.paste(text, in: self)
        } else {
            host?.pastePicture(in: block)
        }
    }

    override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
        if action == #selector(paste(_:)) {
            return UIPasteboard.general.hasStrings || UIPasteboard.general.hasImages
        }
        return super.canPerformAction(action, withSender: sender)
    }

    override func accessibilityActivate() -> Bool {
        host?.activate(self)
        return true
    }

    /// A view with no touches is not a view that the user cannot edit.
    override var accessibilityTraits: UIAccessibilityTraits {
        get { super.accessibilityTraits.subtracting(.notEnabled) }
        set { super.accessibilityTraits = newValue }
    }

    // MARK: UITextViewDelegate

    func textView(
        _ textView: UITextView, shouldChangeTextIn range: NSRange, replacementText text: String
    ) -> Bool {
        switch text {
        case "\n":
            // An input method ends with Return, and does not make a new block.
            guard markedTextRange == nil else { return true }
            host?.enter(in: self)
            return false
        case "\t" where !look.mono:
            host?.tab(in: self)
            return false
        default:
            return true
        }
    }

    func textViewDidChange(_ textView: UITextView) { host?.typed(in: self) }

    func textViewDidChangeSelection(_ textView: UITextView) {
        // At a key, UIKit moves the caret before it tells the new text. The core still has the old text
        // then, and `typed` comes next.
        if isFirstResponder, text == shown.text { host?.updateBars() }
    }

    func textViewDidBeginEditing(_ textView: UITextView) {
        isUserInteractionEnabled = true
        host?.began(self)
    }

    func textViewDidEndEditing(_ textView: UITextView) {
        isUserInteractionEnabled = false
        host?.ended(self)
    }
}

extension NSTextStorage {
    /// Gives the text the attributes of `styled`, which has the same letters.
    fileprivate func setAttributedString(_ styled: NSAttributedString, keeping view: UITextView) {
        let selection = view.selectedRange
        beginEditing()
        styled.enumerateAttributes(in: NSRange(location: 0, length: styled.length)) {
            attributes, range, _ in setAttributes(attributes, range: range)
        }
        endEditing()
        if view.selectedRange != selection { view.selectedRange = selection }
    }
}
