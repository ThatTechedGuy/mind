//! What: This file is responsible for the rows of a table: the bar above it, and each row of cells.
//! Why: a table can have thousands of rows, thus each row is a row of the list, and only the rows on
//! the screen have views.
//! How: a row of cells scrolls sideways, and the editor keeps all the rows of one table at the same
//! place. Each cell has a text view. A row is as high as its highest cell. The lines of a row meet the
//! lines of the next one, thus the row has no space around it. The bar has the menu of the table.

import MindCore
import UIKit

/// The thin bar above a table. A long press on it moves the table, or shows its menu.
final class TableBarCell: RowCell {
    private let grip = UIImageView(image: UIImage(systemName: "ellipsis"))

    override init(style: UITableViewCell.CellStyle, reuseIdentifier: String?) {
        super.init(style: style, reuseIdentifier: reuseIdentifier)
        grip.tintColor = Palette.secondary
        grip.contentMode = .left
        grip.isAccessibilityElement = true
        grip.accessibilityLabel = "Table"
        body.fill(with: grip)
        grip.heightAnchor.constraint(equalToConstant: 24).isActive = true
    }

    override var spoken: [UIView] { [grip] }

    override func padding(_ row: Row) -> (top: CGFloat, bottom: CGFloat) { (4, 0) }
}

final class TableRowCell: RowCell, UIScrollViewDelegate {
    private let scroll = UIScrollView()
    private let stack = UIStackView()
    private var cells: [CellView] = []
    private var table = UUID()

    override init(style: UITableViewCell.CellStyle, reuseIdentifier: String?) {
        super.init(style: style, reuseIdentifier: reuseIdentifier)
        scroll.showsHorizontalScrollIndicator = false
        scroll.delegate = self
        body.fill(with: scroll)
        scroll.fill(with: stack)
        stack.heightAnchor.constraint(equalTo: scroll.heightAnchor).isActive = true
    }

    override func padding(_ row: Row) -> (top: CGFloat, bottom: CGFloat) { (0, 0) }

    override func update(_ row: Row, from old: Row?) {
        guard case .tableRow(let table, let values) = row.kind else { return }
        self.table = table
        while cells.count > values.count { cells.removeLast().removeFromSuperview() }
        while cells.count < values.count {
            let cell = CellView(host: host)
            cells.append(cell)
            stack.addArrangedSubview(cell)
        }
        for (index, value) in values.enumerated() {
            cells[index].show(value, column: index + 1)
        }
        syncScroll()
    }

    override var spoken: [UIView] { cells.map(\.text) }

    func syncScroll() {
        layoutIfNeeded()
        let offset = host?.sideScroll(of: table) ?? 0
        if scroll.contentOffset.x != offset { scroll.contentOffset.x = offset }
    }

    /// Scrolls sideways to the cell of `text`, or to its caret when the cell is wider than the page.
    func reveal(_ caret: CGRect, of text: BlockTextView) {
        guard let cell = text.superview else { return }
        layoutIfNeeded()
        let wide = cell.frame.width > scroll.bounds.width
        let place = scroll.convert(caret, from: text).insetBy(dx: -Metrics.cellPadding, dy: 0)
        scroll.scrollRectToVisible(wide ? place : cell.frame, animated: false)
        host?.scrolled(table: table, to: scroll.contentOffset.x)
    }

    func isRow(of table: UUID) -> Bool { self.table == table }

    func scrollViewDidScroll(_ scrollView: UIScrollView) {
        // Only the row under the finger moves the others.
        if scrollView.isTracking || scrollView.isDecelerating {
            host?.scrolled(table: table, to: scrollView.contentOffset.x)
        }
    }

    override func textView(of block: UUID) -> BlockTextView? {
        cells.first { $0.text.block == block }?.text
    }

    override func textView(at point: CGPoint) -> BlockTextView? {
        cells.first { $0.bounds.contains(convert(point, to: $0)) }?.text
    }
}

/// One cell: its text, its fill, and the lines at its edges.
private final class CellView: UIView {
    let text: BlockTextView
    private var width: NSLayoutConstraint!
    private var lines: [UIView] = []

    init(host: EditorController?) {
        text = BlockTextView(host: host)
        super.init(frame: .zero)
        let padding = Metrics.cellPadding
        // The text view fills the cell only at the top, because another cell can be higher.
        addSubview(text)
        width = widthAnchor.constraint(equalToConstant: 120)
        NSLayoutConstraint.activate([
            width,
            text.topAnchor.constraint(equalTo: topAnchor, constant: padding),
            text.leadingAnchor.constraint(equalTo: leadingAnchor, constant: padding),
            trailingAnchor.constraint(equalTo: text.trailingAnchor, constant: padding),
            bottomAnchor.constraint(greaterThanOrEqualTo: text.bottomAnchor, constant: padding),
        ])
        // Each cell draws all its edges, over the edges of its neighbours.
        for edge in 0..<4 {
            let line = UIView()
            line.backgroundColor = Palette.border
            line.translatesAutoresizingMaskIntoConstraints = false
            addSubview(line)
            let across = edge < 2
            NSLayoutConstraint.activate([
                (across ? line.heightAnchor : line.widthAnchor).constraint(equalToConstant: 0.5),
                (across ? line.widthAnchor : line.heightAnchor).constraint(
                    equalTo: across ? widthAnchor : heightAnchor),
                edge == 1
                    ? line.bottomAnchor.constraint(equalTo: bottomAnchor)
                    : line.topAnchor.constraint(equalTo: topAnchor),
                edge == 3
                    ? line.trailingAnchor.constraint(equalTo: trailingAnchor)
                    : line.leadingAnchor.constraint(equalTo: leadingAnchor),
            ])
        }
    }

    @available(*, unavailable) required init?(coder: NSCoder) { nil }

    func show(_ cell: TableCell, column: Int) {
        width.constant = CGFloat(cell.width)
        backgroundColor = Palette.fill(cell.fill) ?? (cell.header ? Palette.fill(.gray) : nil)
        let name = cell.header ? "Header, column \(column)" : "Column \(column)"
        text.show(cell.text, of: cell.id, look: TextLook(), name: name)
    }
}
