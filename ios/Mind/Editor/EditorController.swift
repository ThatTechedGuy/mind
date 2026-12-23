//! What: This file is responsible for the list of the rows of an open note. It shows each change of
//! the core, and puts the caret in its place.
//! Why: a note can have 10,000 blocks. Only the rows on the screen can have views, and a key must
//! change only its own row.
//! How: a `UITableView` with the title in its first section and the rows in its second. The core has
//! the rows, and the list asks for one row when it comes on the screen. Each action of the user goes to
//! the core, which returns a `Change`. `show` then removes and adds the rows that changed, draws the
//! rows on the screen again, and moves the keyboard to the caret. The extensions in the other files
//! have the keys, the menus, the drag, and the pictures.

import MindCore
import UIKit

final class EditorController: UIViewController, RowHost {
    let app: AppModel
    let note: OpenNote
    var editor: Editor { note.editor }
    var pictures: Pictures { app.pictures }

    let table = UITableView(frame: .zero, style: .plain)
    /// The section of the rows. Section 0 has the title.
    static let rows = 1
    /// The number of rows that the list has now.
    private var count: Int
    /// The text view that the user edits, or `nil`.
    private(set) weak var focused: BlockTextView?
    lazy var keyboardBar = makeKeyboardBar()
    lazy var selectionBar = makeSelectionBar()
    lazy var slashPanel = SlashPanel { [weak self] kind in self?.pick(kind) }
    /// The line that shows the place of a drop.
    let dropLine = UIView()
    /// The side scroll of each table.
    private var sideScrolls: [UUID: CGFloat] = [:]
    /// The last block that the user selected, or `nil` with no selection.
    var selected: UUID?
    /// The empty picture block that waits for a picture.
    var pictureTarget: UUID?

    init(app: AppModel, note: OpenNote) {
        (self.app, self.note) = (app, note)
        count = Int(note.editor.rowCount())
        super.init(nibName: nil, bundle: nil)
        note.view = self
    }

    @available(*, unavailable) required init?(coder: NSCoder) { nil }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = Palette.page
        table.backgroundColor = .clear
        table.separatorStyle = .none
        table.allowsSelection = false
        table.keyboardDismissMode = .interactive
        table.rowHeight = UITableView.automaticDimension
        table.estimatedRowHeight = 32
        // The editor tells the list each new height itself, with no animation.
        table.selfSizingInvalidation = .disabled
        table.dataSource = self
        table.delegate = self
        table.dragInteractionEnabled = true
        table.dragDelegate = self
        table.dropDelegate = self
        table.accessibilityIdentifier = "page"
        table.register(TitleCell.self, forCellReuseIdentifier: "title")
        for cell in [
            TextCell.self, ImageCell.self, ArtifactCell.self, TabsCell.self, TableBarCell.self,
            TableRowCell.self,
        ] as [RowCell.Type] {
            table.register(cell, forCellReuseIdentifier: String(describing: cell))
        }
        // The space below the last row takes a tap that adds a paragraph.
        table.tableFooterView = UIView(frame: CGRect(x: 0, y: 0, width: 0, height: 240))
        let tap = UITapGestureRecognizer(target: self, action: #selector(tapped))
        tap.delegate = self
        table.addGestureRecognizer(tap)
        layout()
        registerForTraitChanges([UITraitPreferredContentSizeCategory.self]) {
            (self: Self, _: UITraitCollection) in
            for case let cell as RowCell in self.table.visibleCells { cell.forget() }
            self.table.reloadData()
        }
    }

    private func layout() {
        for part in [table, slashPanel, selectionBar] {
            part.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(part)
        }
        slashPanel.isHidden = true
        selectionBar.isHidden = true
        dropLine.backgroundColor = Palette.accent
        dropLine.isHidden = true
        table.addSubview(dropLine)
        view.keyboardLayoutGuide.usesBottomSafeArea = false
        let keyboard = view.keyboardLayoutGuide.topAnchor
        NSLayoutConstraint.activate([
            table.topAnchor.constraint(equalTo: view.topAnchor),
            table.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            table.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            table.bottomAnchor.constraint(equalTo: keyboard),
            slashPanel.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 8),
            slashPanel.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -8),
            slashPanel.bottomAnchor.constraint(equalTo: keyboard, constant: -8),
            selectionBar.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            selectionBar.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            selectionBar.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor),
        ])
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        let columns = view.bounds.width - Metrics.pageSide * 2
        if pageWidth != columns {
            pageWidth = columns
            // The text wraps in new places, such as after a turn of the iPhone.
            for case let cell as RowCell in table.visibleCells { cell.forget() }
            table.reloadData()
        }
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        // The user made this note just now, thus the title is the next thing to type.
        guard note.title.isEmpty, count == 1, editor.row(row: 0)?.text.text.isEmpty == true else {
            return
        }
        (table.cellForRow(at: IndexPath(row: 0, section: 0)) as? TitleCell)?.focus()
    }

    /// The width of the text column.
    private(set) var pageWidth: CGFloat = 0

    // MARK: Changes

    /// Shows what an action changed, and saves the note. The keyboard follows the caret only while
    /// the user edits, or with `focus`. Thus a command of a menu does not open the keyboard.
    func show(_ change: Change, focus: Bool) {
        let edits = focus || focused != nil
        let moved = change.removed > 0 || change.inserted > 0
        if edits, moved, let caret = change.caret, let next = textView(of: caret.block) {
            // The view with the keyboard can go away. When the next one is on the screen, it takes
            // the keyboard first, thus the keyboard stays up.
            take(next)
        }
        UIView.performWithoutAnimation {
            if moved { moveRows(change) }
            let resized = drawVisibleRows()
            if moved || resized { heightChanged() }
        }
        if edits, let caret = change.caret { place(caret) }
        // The block of the keyboard can go away, or become a kind with no text, such as an image.
        if let focused, textView(of: focused.block) !== focused { focused.resignFirstResponder() }
        note.changed()
        updateBars()
    }

    func show(_ change: Change) { show(change, focus: false) }

    private func moveRows(_ change: Change) {
        let start = Int(change.start)
        let paths = { (count: UInt32) in
            (start..<start + Int(count)).map { IndexPath(row: $0, section: Self.rows) }
        }
        table.performBatchUpdates {
            count = Int(editor.rowCount())
            table.deleteRows(at: paths(change.removed), with: .none)
            table.insertRows(at: paths(change.inserted), with: .none)
        }
    }

    /// Draws the rows on the screen again. A row with the same values does nothing. Returns true when
    /// the height of a row can be new.
    private func drawVisibleRows() -> Bool {
        var other: [IndexPath] = []
        var resized = false
        for path in table.indexPathsForVisibleRows ?? [] where path.section == Self.rows {
            guard let row = editor.row(row: UInt32(path.row)),
                let cell = table.cellForRow(at: path) as? RowCell
            else { continue }
            if type(of: cell) != Self.cell(for: row.kind) {
                other.append(path)
            } else if cell.row != row {
                cell.show(row)
                resized = resized || cell.needsHeight()
            }
        }
        if !other.isEmpty { table.reloadRows(at: other, with: .none) }
        return resized || !other.isEmpty
    }

    func heightChanged() {
        UIView.performWithoutAnimation { table.performBatchUpdates(nil) }
    }

    /// The class of the cell for a row of kind `kind`.
    private static func cell(for kind: RowKind) -> RowCell.Type {
        switch kind {
        case .image: ImageCell.self
        case .artifact(let page, _, _): page ? ArtifactCell.self : TextCell.self
        case .tabs: TabsCell.self
        case .table: TableBarCell.self
        case .tableRow: TableRowCell.self
        case .paragraph, .heading, .bullet, .numbered, .todo, .toggle, .quote, .divider, .code,
            .callout:
            TextCell.self
        }
    }

    // MARK: Caret

    /// The text view of block `block`, when its row is on the screen.
    private func textView(of block: UUID) -> BlockTextView? {
        for case let cell as RowCell in table.visibleCells {
            if let view = cell.textView(of: block) { return view }
        }
        return nil
    }

    /// Gives `view` the keyboard.
    func take(_ view: BlockTextView) {
        guard !view.isFirstResponder else { return }
        view.isUserInteractionEnabled = true
        view.inputAccessoryView = keyboardBar
        view.becomeFirstResponder()
    }

    private func place(_ caret: CaretPlace) {
        let path = IndexPath(row: Int(caret.row), section: Self.rows)
        table.layoutIfNeeded()
        if table.cellForRow(at: path) == nil {
            table.scrollToRow(at: path, at: .middle, animated: false)
            table.layoutIfNeeded()
        }
        guard let cell = table.cellForRow(at: path) as? RowCell,
            let view = cell.textView(of: caret.block)
        else { return }
        take(view)
        view.selectedRange = NSRange(location: Int(caret.offset), length: 0)
        reveal(view)
    }

    /// Scrolls the caret onto the screen.
    func reveal(_ view: BlockTextView) {
        guard let position = view.selectedTextRange?.end else { return }
        var caret = table.convert(view.caretRect(for: position), from: view)
        guard !caret.isNull, !caret.isInfinite else { return }
        caret = caret.insetBy(dx: 0, dy: -16)
        // The table must not scroll sideways.
        (caret.origin.x, caret.size.width) = (0, 1)
        table.scrollRectToVisible(caret, animated: false)
    }

    func began(_ view: BlockTextView) {
        focused = view
        endSelection()
        updateBars()
    }

    func ended(_ view: BlockTextView) {
        guard focused === view else { return }
        focused = nil
        editor.closeSlash()
        updateBars()
    }

    // MARK: Side scroll of the tables

    func scrolled(table id: UUID, to offset: CGFloat) {
        sideScrolls[id] = offset
        for case let cell as TableRowCell in table.visibleCells where cell.isRow(of: id) {
            cell.syncScroll()
        }
    }

    func sideScroll(of table: UUID) -> CGFloat { sideScrolls[table] ?? 0 }
}

// MARK: - The list

extension EditorController: UITableViewDataSource, UITableViewDelegate {
    func numberOfSections(in tableView: UITableView) -> Int { 2 }

    func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int {
        section == Self.rows ? count : 1
    }

    func tableView(_ tableView: UITableView, cellForRowAt path: IndexPath) -> UITableViewCell {
        guard path.section == Self.rows, let row = editor.row(row: UInt32(path.row)) else {
            let cell = tableView.dequeueReusableCell(withIdentifier: "title", for: path)
            (cell as? TitleCell)?.show(note, icon: icon, editor: self)
            return cell
        }
        let name = String(describing: Self.cell(for: row.kind))
        let cell = tableView.dequeueReusableCell(withIdentifier: name, for: path)
        if let cell = cell as? RowCell {
            cell.host = self
            cell.show(row)
        }
        return cell
    }

    func tableView(
        _ tableView: UITableView, willDisplay cell: UITableViewCell, forRowAt path: IndexPath
    ) {
        (cell as? ArtifactCell)?.showPage()
        (cell as? TableRowCell)?.syncScroll()
    }

    func tableView(
        _ tableView: UITableView, didEndDisplaying cell: UITableViewCell, forRowAt path: IndexPath
    ) {
        (cell as? ArtifactCell)?.dropPage()
    }

    private var icon: String? { app.store.note(id: note.id)?.icon }

    /// Shows a title or an icon that changed in another place, such as the sidebar.
    func showTitle() {
        let path = IndexPath(row: 0, section: 0)
        guard let cell = table.cellForRow(at: path) as? TitleCell else { return }
        cell.show(note, icon: icon, editor: self)
        heightChanged()
    }
}

extension UITableView {
    /// The place of the row that has `view` in it.
    func indexPath(for view: UIView) -> IndexPath? {
        var parent: UIView? = view
        while let next = parent, !(next is UITableViewCell) { parent = next.superview }
        return (parent as? UITableViewCell).flatMap(indexPath(for:))
    }
}
