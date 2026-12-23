//! What: This file is responsible for the bar above the keyboard and the bar of the selected blocks.
//! Why: an iPhone has no shortcuts and no hover, thus each command of the text and of the blocks needs
//! a button that a finger can hit.
//! How: `ButtonBar` is a row of buttons that scrolls sideways, with one button that stays at the right
//! end. The buttons are made one time, and a key changes only their tint. The menus are made when they
//! open.

import MindCore
import UIKit

/// One button of a bar.
struct BarButton {
    let icon: String
    let label: String
    var mark: TextMark?
    /// True for a button that shows only in a cell of a table.
    var inCell = false
    var menu: (() -> [UIMenuElement])?
    var action: (() -> Void)?
}

final class ButtonBar: UIInputView {
    private var marks: [(TextMark, UIButton)] = []
    private var link: UIButton?
    private var cellButtons: [UIButton] = []

    init(_ buttons: [BarButton], end: BarButton) {
        super.init(
            frame: CGRect(x: 0, y: 0, width: 0, height: Metrics.touch), inputViewStyle: .default)
        backgroundColor = Palette.elevated
        let scroll = UIScrollView()
        scroll.showsHorizontalScrollIndicator = false
        let stack = UIStackView(arrangedSubviews: buttons.map(makeButton))
        scroll.fill(with: stack)
        let last = makeButton(end)
        let line = UIView()
        line.backgroundColor = Palette.border
        for view in [scroll, last, line] {
            view.translatesAutoresizingMaskIntoConstraints = false
            addSubview(view)
        }
        NSLayoutConstraint.activate([
            scroll.leadingAnchor.constraint(equalTo: leadingAnchor),
            scroll.topAnchor.constraint(equalTo: topAnchor),
            scroll.bottomAnchor.constraint(equalTo: bottomAnchor),
            scroll.trailingAnchor.constraint(equalTo: last.leadingAnchor),
            stack.heightAnchor.constraint(equalTo: scroll.heightAnchor),
            last.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -4),
            last.topAnchor.constraint(equalTo: topAnchor),
            heightAnchor.constraint(equalToConstant: Metrics.touch),
            line.topAnchor.constraint(equalTo: topAnchor),
            line.leadingAnchor.constraint(equalTo: leadingAnchor),
            line.trailingAnchor.constraint(equalTo: trailingAnchor),
            line.heightAnchor.constraint(equalToConstant: 0.5),
        ])
    }

    @available(*, unavailable) required init?(coder: NSCoder) { nil }

    private func makeButton(_ item: BarButton) -> UIButton {
        let button = UIButton(type: .system)
        let size = UIImage.SymbolConfiguration(pointSize: 17)
        button.setImage(UIImage(systemName: item.icon, withConfiguration: size), for: .normal)
        button.tintColor = Palette.secondary
        button.accessibilityLabel = item.label
        button.widthAnchor.constraint(equalToConstant: Metrics.touch).isActive = true
        button.heightAnchor.constraint(equalToConstant: Metrics.touch).isActive = true
        if let menu = item.menu {
            button.menu = UIMenu(children: [UIDeferredMenuElement.uncached { $0(menu()) }])
            button.showsMenuAsPrimaryAction = true
        }
        if let action = item.action {
            button.addAction(UIAction { _ in action() }, for: .touchUpInside)
        }
        if let mark = item.mark { marks.append((mark, button)) }
        if item.icon == "link" { link = button }
        if item.inCell { cellButtons.append(button) }
        return button
    }

    /// Shows which styles the selected text has.
    func show(style: TextStyle?, inCell: Bool) {
        for (mark, button) in marks { light(button, style?.marks.contains(mark) == true) }
        if let link { light(link, style?.link != nil) }
        for button in cellButtons where button.isHidden == inCell { button.isHidden = !inCell }
    }

    private func light(_ button: UIButton, _ on: Bool) {
        button.tintColor = on ? Palette.accent : Palette.secondary
        button.accessibilityTraits = on ? [.button, .selected] : .button
    }
}

extension EditorController {
    /// Does `action` on the text that the user edits.
    private func onText(_ action: @escaping (Editor, UUID, Range<UInt32>) -> Change) -> () -> Void {
        { [weak self] in
            guard let self, let view = focused else { return }
            show(action(editor, view.block, view.range))
        }
    }

    private func mark(_ mark: TextMark, _ icon: String, _ label: String) -> BarButton {
        BarButton(
            icon: icon, label: label, mark: mark,
            action: onText {
                $0.toggleMark(block: $1, start: $2.lowerBound, end: $2.upperBound, mark: mark)
            })
    }

    func makeKeyboardBar() -> ButtonBar {
        ButtonBar(
            [
                BarButton(
                    icon: "arrow.right.to.line", label: "Next cell", inCell: true,
                    action: onText { editor, block, _ in editor.nextCell(block: block, back: false) }),
                BarButton(
                    icon: "plus", label: "Add a block",
                    action: onText { editor, block, _ in editor.addBelow(block: block) }),
                BarButton(
                    icon: "ellipsis.circle", label: "Block menu",
                    menu: { [weak self] in
                        guard let self, let view = focused, let row = row(of: view) else { return [] }
                        return menu(of: row, cell: row.isTableRow ? view.block : nil)
                    }),
                mark(.bold, "bold", "Bold"),
                mark(.italic, "italic", "Italic"),
                mark(.underline, "underline", "Underline"),
                mark(.strikethrough, "strikethrough", "Strikethrough"),
                mark(.code, "chevron.left.forwardslash.chevron.right", "Code"),
                BarButton(icon: "link", label: "Link", action: { [weak self] in self?.editLink() }),
                BarButton(
                    icon: "paintpalette", label: "Colour",
                    menu: { [weak self] in self?.textColours() ?? [] }),
                BarButton(
                    icon: "decrease.indent", label: "Move left",
                    action: onText { editor, block, _ in editor.indent(block: block, back: true) }),
                BarButton(
                    icon: "increase.indent", label: "Move right",
                    action: onText { editor, block, _ in editor.indent(block: block, back: false) }),
                BarButton(
                    icon: "arrow.uturn.backward", label: "Undo",
                    action: onText { editor, _, _ in editor.undo(redo: false) }),
                BarButton(
                    icon: "arrow.uturn.forward", label: "Redo",
                    action: onText { editor, _, _ in editor.undo(redo: true) }),
            ],
            end: BarButton(
                icon: "keyboard.chevron.compact.down", label: "Hide the keyboard",
                action: { [weak self] in self?.focused?.resignFirstResponder() }))
    }

    private func textColours() -> [UIMenuElement] {
        guard let view = focused else { return [] }
        let (block, range) = (view.block, view.range)
        let colours = { [weak self] (highlight: Bool) in
            TextColour.allCases.map { colour in
                UIAction(
                    title: colour.name,
                    image: colour.swatch(fill: highlight)
                ) { _ in
                    guard let self else { return }
                    self.show(
                        self.editor.paint(
                            block: block, start: range.lowerBound, end: range.upperBound,
                            colour: colour, highlight: highlight))
                }
            }
        }
        return [
            UIMenu(title: "Text", children: colours(false)),
            UIMenu(title: "Highlight", children: colours(true)),
        ]
    }

    /// Asks the address of the link of the selected text. With no selection, nothing gets a link.
    private func editLink() {
        guard let view = focused, !view.range.isEmpty else { return }
        let (block, range) = (view.block, view.range)
        let (start, end) = (range.lowerBound, range.upperBound)
        let old = editor.styleAt(block: block, start: start, end: end)?.link ?? ""
        askName(title: "Link", value: old) { [weak self] address in
            guard let self else { return }
            show(editor.setLink(block: block, start: start, end: end, typed: address))
        }
    }

    /// Asks a short text, such as a name, and gives it to `done`.
    func askName(title: String, value: String, _ done: @escaping (String) -> Void) {
        let alert = UIAlertController(title: title, message: nil, preferredStyle: .alert)
        alert.addTextField {
            $0.text = value
            $0.accessibilityLabel = title
            $0.font = .systemFont(ofSize: Metrics.scaled(16))
            $0.clearButtonMode = .whileEditing
        }
        alert.addAction(UIAlertAction(title: "Cancel", style: .cancel))
        alert.addAction(
            UIAlertAction(title: "Save", style: .default) { [weak alert] _ in
                done(alert?.textFields?.first?.text ?? "")
            })
        present(alert, animated: true)
    }
}

extension TextColour {
    var name: String {
        switch self {
        case .default: "Default"
        case .gray: "Gray"
        case .brown: "Brown"
        case .orange: "Orange"
        case .yellow: "Yellow"
        case .green: "Green"
        case .blue: "Blue"
        case .purple: "Purple"
        case .pink: "Pink"
        case .red: "Red"
        }
    }

    /// A sample of the colour for a menu.
    func swatch(fill: Bool) -> UIImage? {
        let colour = fill ? Palette.fill(self) : Palette.text(self) ?? Palette.primary
        return UIImage(systemName: colour == nil ? "square.slash" : "square.fill")?
            .withTintColor(colour ?? Palette.secondary, renderingMode: .alwaysOriginal)
    }
}
