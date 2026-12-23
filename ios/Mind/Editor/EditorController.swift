//! What: This file is responsible for the list of the rows of an open note. It shows each change of
//! the core, and puts the caret in its place.
//! Why: a note can have 10,000 blocks. Only the rows on the screen can have views, and a key must
//! change only its own row.
//! How: a `UITableView` with the title in its first section and the rows in its second. The core has
//! the rows, and the list asks for one row when it comes on the screen. Each action of the user goes to
//! the core, which returns a `Change`. `show` then removes and adds the rows that changed, draws the
//! rows on the screen again, and moves the keyboard to the caret. `act` does both parts. The
//! extensions in the other files have the keys, the menus, the drag, and the pictures.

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
    /// The height of each row that the list has now, or a guess until the row shows. Without them, the
    /// list guesses again after each change, and the row of the keyboard then shows over another row.
    private var heights: [CGFloat]
    private var titleHeight = guess
    private static let guess: CGFloat = 32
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
    /// The block that opened the picker of a picture.
    var pictureTarget: UUID?

    init(app: AppModel, note: OpenNote) {
        (self.app, self.note) = (app, note)
        heights = Array(repeating: Self.guess, count: Int(note.editor.rowCount()))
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
        // The editor tells the list each new height itself, with no animation.
        table.selfSizingInvalidation = .disabled
        table.dataSource = self
        table.delegate = self
        table.dragInteractionEnabled = true
        table.dragDelegate = self
        table.dropDelegate = self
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
            (self: Self, _: UITraitCollection) in self.drawAgain()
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
            drawAgain()
        }
    }

    /// Draws all the rows again. The list takes the keyboard away, thus the text gets it back.
    private func drawAgain() {
        var caret: CaretPlace?
        if let focused, let path = focused.rowCell.flatMap(table.indexPath(for:)) {
            let offset = focused.range.upperBound
            caret = CaretPlace(block: focused.block, row: UInt32(path.row), offset: offset)
        }
        let editsTitle = titleCell?.isEdited == true
        for case let cell as RowCell in table.visibleCells { cell.forget() }
        table.reloadData()
        if let caret { place(caret) }
        if editsTitle {
            table.layoutIfNeeded()
            titleCell?.focus()
        }
    }

    private var titleCell: TitleCell? {
        table.cellForRow(at: IndexPath(row: 0, section: 0)) as? TitleCell
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        // The user made this note just now, thus the title is the next thing to type.
        guard note.title.isEmpty, heights.count == 1, editor.row(row: 0)?.text.text.isEmpty == true else {
            return
        }
        titleCell?.focus()
    }

    /// The width of the text column.
    private(set) var pageWidth: CGFloat = 0

    // MARK: Changes

    /// Does one action of the user on the note, and shows what it changed.
    func act(focus: Bool, _ action: (Editor) -> Change) {
        if let focused, focused.markedTextRange != nil {
            // The input method ends, because the action can move the text that it composes.
            focused.unmarkText()
            typed(in: focused)
        }
        show(action(editor), focus: focus)
    }

    func act(_ action: (Editor) -> Change) { act(focus: false, action) }

    /// The cells that show rows now, with their places. The list keeps the cell of the keyboard, but
    /// `visibleCells` does not have it after the user scrolls away, or before the next layout.
    private var liveCells: [(path: IndexPath, cell: RowCell)] {
        var cells = table.visibleCells
        if let edited = focused?.rowCell, !cells.contains(edited) { cells.append(edited) }
        return cells.compactMap { cell in
            guard let cell = cell as? RowCell, let path = table.indexPath(for: cell) else { return nil }
            return (path, cell)
        }
    }

    /// Shows what an action changed, and saves the note. The keyboard follows the caret only while
    /// the user edits, or with `focus`. Thus a command of a menu does not open the keyboard.
    func show(_ change: Change, focus: Bool = false) {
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

    private func moveRows(_ change: Change) {
        let start = Int(change.start)
        let paths = { (count: UInt32) in
            (start..<start + Int(count)).map { IndexPath(row: $0, section: Self.rows) }
        }
        table.performBatchUpdates {
            heights.replaceSubrange(
                start..<start + Int(change.removed),
                with: repeatElement(Self.guess, count: Int(change.inserted)))
            table.deleteRows(at: paths(change.removed), with: .none)
            table.insertRows(at: paths(change.inserted), with: .none)
        }
    }

    /// Draws the rows on the screen again. A row with the same values does nothing. Returns true when
    /// the height of a row can be new.
    private func drawVisibleRows() -> Bool {
        var other: [IndexPath] = []
        var resized = false
        for (path, cell) in liveCells {
            guard let row = editor.row(row: UInt32(path.row)) else { continue }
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
        for path in table.indexPathsForVisibleRows ?? [] { keepHeight(of: path) }
    }

    private func keepHeight(of path: IndexPath) {
        let height = table.rectForRow(at: path).height
        if path.section == Self.rows { heights[path.row] = height } else { titleHeight = height }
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
        liveCells.lazy.compactMap { $0.cell.textView(of: block) }.first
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
        section == Self.rows ? heights.count : 1
    }

    func tableView(
        _ tableView: UITableView, estimatedHeightForRowAt path: IndexPath
    ) -> CGFloat {
        path.section == Self.rows ? heights[path.row] : titleHeight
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
        keepHeight(of: path)
        // The list makes some rows before they show, and a change can come in between.
        if path.section == Self.rows, let cell = cell as? RowCell,
            let row = editor.row(row: UInt32(path.row)), row != cell.row
        {
            if type(of: cell) == Self.cell(for: row.kind) {
                cell.show(row)
            } else {
                Task { if drawVisibleRows() { heightChanged() } }
            }
        }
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
        guard let titleCell else { return }
        titleCell.show(note, icon: icon, editor: self)
        heightChanged()
    }
}
