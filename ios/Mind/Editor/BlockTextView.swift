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

/// What a text view tells the editor.
protocol BlockTextViewHost: AnyObject {
    func typed(in view: BlockTextView)
    func enter(in view: BlockTextView)
    func backspaceAtStart(of view: BlockTextView)
    func tab(in view: BlockTextView)
    func paste(_ text: String, in view: BlockTextView)
    func pastePicture(_ picture: Data, in view: BlockTextView)
    func selectionChanged(in view: BlockTextView)
    func began(_ view: BlockTextView)
    func ended(_ view: BlockTextView)
    /// VoiceOver asks to edit the text.
    func activate(_ view: BlockTextView)
    /// The commands on the block for VoiceOver, which has no long press and no drag.
    func actions(for view: BlockTextView) -> [UIAccessibilityCustomAction]
}

final class BlockTextView: UITextView, UITextViewDelegate {
    private(set) var block = UUID()
    private var look = TextLook()
    private var shown = RichText(text: "", styles: [], code: [])
    private weak var host: BlockTextViewHost?

    init(host: BlockTextViewHost?) {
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
        delegate = self
        accessibilityIdentifier = "block"
        setContentCompressionResistancePriority(.required, for: .vertical)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { nil }

    /// Shows `text` of block `block`. `name` is the kind of the block for VoiceOver.
    func show(_ text: RichText, of block: UUID, look: TextLook, name: String) {
        let same = self.block == block && self.look == look && shown == text
        self.block = block
        accessibilityLabel = name
        if same, self.text == text.text { return }
        // An input method would lose its text.
        guard markedTextRange == nil else { return }
        (self.look, shown) = (look, text)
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

    /// The link at `point`, or `nil`.
    func link(at point: CGPoint) -> String? {
        guard let position = characterRange(at: point) else { return nil }
        let offset = self.offset(from: beginningOfDocument, to: position.start)
        guard offset < textStorage.length else { return nil }
        // A tap in the space after the last letter of a line is not on the link.
        guard firstRect(for: position).insetBy(dx: -4, dy: -4).contains(point) else { return nil }
        return textStorage.attribute(.mindLink, at: offset, effectiveRange: nil) as? String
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
        let clipboard = UIPasteboard.general
        let pictures = [UTTypes.png, UTTypes.jpeg, UTTypes.heic, UTTypes.gif, UTTypes.webP]
        if let text = clipboard.string {
            host?.paste(text, in: self)
        } else if let picture = pictures.lazy.compactMap({ clipboard.data(forPasteboardType: $0) }).first
        {
            host?.pastePicture(picture, in: self)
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

    override var accessibilityCustomActions: [UIAccessibilityCustomAction]? {
        get { host?.actions(for: self) }
        set {}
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
        // UIKit takes the style of the letter before the caret, but the core has the rule.
        if isFirstResponder { host?.selectionChanged(in: self) }
    }

    func textViewDidBeginEditing(_ textView: UITextView) {
        isUserInteractionEnabled = true
        host?.began(self)
    }

    func textViewDidEndEditing(_ textView: UITextView) {
        isUserInteractionEnabled = false
        selectedRange = NSRange(location: 0, length: 0)
        host?.ended(self)
    }
}

/// The names of the picture formats on the clipboard.
private enum UTTypes {
    static let png = "public.png"
    static let jpeg = "public.jpeg"
    static let heic = "public.heic"
    static let gif = "com.compuserve.gif"
    static let webP = "org.webmproject.webp"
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
