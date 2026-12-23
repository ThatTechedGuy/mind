//! What: This file is responsible for the menu of a block and of a cell of a table, and for the
//! selection of many blocks.
//! Why: a long press takes the place of the handle that shows on hover on the Mac. A person who uses
//! VoiceOver has the same commands as actions.
//! How: the list asks for the menu of the row under the finger. The names of the kinds and of the
//! entries of a table come from the core. "Select" starts the selection: a tap then selects up to that
//! block, and the bar at the bottom changes all the selected blocks. The core knows which blocks are
//! selected.

import MindCore
import UIKit

extension EditorController {
    func tableView(
        _ tableView: UITableView, contextMenuConfigurationForRowAt path: IndexPath, point: CGPoint
    ) -> UIContextMenuConfiguration? {
        guard path.section == Self.rows, let cell = table.cellForRow(at: path) as? RowCell,
            let row = cell.row
        else { return nil }
        let text = cell.textView(at: table.convert(point, to: cell))
        // A long press in the text that the user edits moves the caret.
        if text?.isFirstResponder == true { return nil }
        let block = row.isTableRow ? text?.block : nil
        return UIContextMenuConfiguration(actionProvider: { [weak self] _ in
            UIMenu(children: self?.menu(of: row, cell: block) ?? [])
        })
    }

    /// The commands on `row`, and on `cell` when the row is a row of a table.
    func menu(of row: Row, cell: UUID?) -> [UIMenuElement] {
        if let cell { return tableMenu(of: cell) }
        let id = row.id
        var menu: [UIMenuElement] = []
        if row.kind != .table { menu.append(turnInto(id)) }
        if case .callout = row.kind {
            menu.append(fills("Colour", TextColour.allCases.filter { $0 != .default }, of: id))
        }
        menu.append(contentsOf: [
            command("Duplicate", "doc.on.doc") { $0.duplicate(block: id) },
            command("Move left", "decrease.indent") { $0.indent(block: id, back: true) },
            command("Move right", "increase.indent") { $0.indent(block: id, back: false) },
            UIAction(title: "Select", image: UIImage(systemName: "checkmark.circle")) {
                [weak self] _ in self?.select(id, extend: false)
            },
            command("Delete", "trash", removes: true) { $0.remove(block: id) },
        ])
        return menu
    }

    private func command(
        _ title: String, _ icon: String, removes: Bool = false,
        _ action: @escaping (Editor) -> Change
    ) -> UIAction {
        UIAction(
            title: title, image: UIImage(systemName: icon),
            attributes: removes ? .destructive : []
        ) { [weak self] _ in
            guard let self else { return }
            show(action(editor))
        }
    }

    private func turnInto(_ block: UUID) -> UIMenu {
        UIMenu(
            title: "Turn into", image: UIImage(systemName: "arrow.triangle.2.circlepath"),
            children: kindChoices().map { kind in
                command(kindName(kind: kind), kind.icon) { $0.turnInto(block: block, kind: kind) }
            })
    }

    /// A menu of the fills of the block or the cell `block`.
    private func fills(_ title: String, _ colours: [TextColour], of block: UUID) -> UIMenu {
        UIMenu(
            title: title, image: UIImage(systemName: "paintpalette"),
            children: colours.map { colour in
                UIAction(
                    title: colour == .default ? "No fill" : colour.name,
                    image: colour.swatch(fill: true)
                ) { [weak self] _ in
                    guard let self else { return }
                    show(editor.setFill(block: block, colour: colour))
                }
            })
    }

    // MARK: Tables

    private func tableMenu(of cell: UUID) -> [UIMenuElement] {
        let page = Float(pageWidth)
        var menu: [UIMenuElement] = editor.tableMenu(cell: cell).map { entry in
            if entry.asksColour { return fills(entry.name, TextColour.allCases, of: cell) }
            return UIAction(
                title: entry.name, attributes: entry.removes ? .destructive : [],
                state: entry.on ? .on : .off
            ) { [weak self] _ in
                guard let self else { return }
                show(editor.tableAction(cell: cell, number: entry.number, page: page))
            }
        }
        // On the Mac, a drag of an edge or of a handle does these.
        let widths: [(String, Float)] = [("Narrow", 80), ("Normal", 120), ("Wide", 200), ("Very wide", 320)]
        menu.insert(
            UIMenu(
                options: .displayInline,
                children: [
                    UIMenu(
                        title: "Column width", image: UIImage(systemName: "arrow.left.and.right"),
                        children: widths.map { name, width in
                            command(name, "rectangle") { $0.setColumnWidth(cell: cell, width: width) }
                        }),
                    command("Move column left", "arrow.left") { $0.moveColumn(cell: cell, left: true) },
                    command("Move column right", "arrow.right") {
                        $0.moveColumn(cell: cell, left: false)
                    },
                ]), at: 0)
        return menu
    }

    // MARK: Selection

    /// Selects the block `id`, or with `extend`, the blocks from the first selected block to it.
    func select(_ id: UUID, extend: Bool) {
        focused?.resignFirstResponder()
        editor.select(block: id, extend: extend)
        selected = id
        selectionBar.isHidden = false
        // The bar covers the last rows.
        table.contentInset.bottom = Metrics.touch
        show(Change(start: 0, removed: 0, inserted: 0, caret: nil))
    }

    func endSelection() {
        guard !selectionBar.isHidden else { return }
        editor.endSelection()
        selected = nil
        selectionBar.isHidden = true
        table.contentInset.bottom = 0
        show(Change(start: 0, removed: 0, inserted: 0, caret: nil))
    }

    func makeSelectionBar() -> ButtonBar {
        let onBlocks = { [weak self] (action: @escaping (Editor, UUID) -> Change) in
            {
                guard let self, let selected = self.selected else { return }
                self.show(action(self.editor, selected))
            }
        }
        return ButtonBar(
            [
                BarButton(
                    icon: "arrow.triangle.2.circlepath", label: "Turn into",
                    menu: { [weak self] in
                        guard let self, let selected else { return [] }
                        return turnInto(selected).children
                    }),
                BarButton(
                    icon: "arrow.up", label: "Move up",
                    action: onBlocks { $0.moveStep(block: $1, down: false) }),
                BarButton(
                    icon: "arrow.down", label: "Move down",
                    action: onBlocks { $0.moveStep(block: $1, down: true) }),
                BarButton(
                    icon: "decrease.indent", label: "Move left",
                    action: onBlocks { $0.indent(block: $1, back: true) }),
                BarButton(
                    icon: "increase.indent", label: "Move right",
                    action: onBlocks { $0.indent(block: $1, back: false) }),
                BarButton(
                    icon: "trash", label: "Delete",
                    action: { [weak self] in
                        onBlocks { $0.remove(block: $1) }()
                        self?.endSelection()
                    }),
                BarButton(
                    icon: "arrow.uturn.backward", label: "Undo",
                    action: onBlocks { editor, _ in editor.undo(redo: false) }),
            ],
            end: BarButton(
                icon: "checkmark", label: "End the selection",
                action: { [weak self] in self?.endSelection() }))
    }

    // MARK: VoiceOver

    func actions(for view: BlockTextView) -> [UIAccessibilityCustomAction] {
        let id = row(of: view)?.id ?? view.block
        let action = { [weak self] (name: String, action: @escaping (Editor) -> Change) in
            UIAccessibilityCustomAction(name: name) { _ in
                guard let self else { return false }
                self.show(action(self.editor))
                return true
            }
        }
        return [
            action("Move up") { $0.moveStep(block: id, down: false) },
            action("Move down") { $0.moveStep(block: id, down: true) },
            action("Move left") { $0.indent(block: id, back: true) },
            action("Move right") { $0.indent(block: id, back: false) },
            action("Duplicate") { $0.duplicate(block: id) },
            action("Delete") { $0.remove(block: id) },
        ]
    }
}

extension KindChoice {
    /// The symbol of the kind in the menus.
    var icon: String {
        switch self {
        case .paragraph: "text.alignleft"
        case .heading1: "1.square"
        case .heading2: "2.square"
        case .heading3: "3.square"
        case .heading4: "4.square"
        case .bullet: "list.bullet"
        case .numbered: "list.number"
        case .todo: "checkmark.square"
        case .toggle, .toggleHeading1, .toggleHeading2, .toggleHeading3, .toggleHeading4:
            "chevron.right"
        case .quote: "text.quote"
        case .divider: "minus"
        case .code: "chevron.left.forwardslash.chevron.right"
        case .callout: "lightbulb"
        case .tabs: "rectangle.topthird.inset.filled"
        case .image: "photo"
        case .artifact: "globe"
        case .table: "tablecells"
        }
    }
}
