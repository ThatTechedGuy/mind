//! What: This file is responsible for the parts that all the rows of a note share: the indent, the
//! space above and below, and the fill of a selected block.
//! Why: each kind of row has its own view, and all of them must line up.
//! How: `RowCell` is the base class. A row draws again only when its values changed, because the
//! editor shows all the rows on the screen after each action. `RowHost` is the editor, as the rows see
//! it.

import MindCore
import UIKit

/// What a row asks the editor.
protocol RowHost: BlockTextViewHost {
    var editor: Editor { get }
    var pictures: Pictures { get }
    /// Shows what `change` changed, and saves the note.
    func show(_ change: Change)
    /// Tells the list that the height of a row changed.
    func heightChanged()
    func pickPicture(for block: UUID, from view: UIView)
    func openLink(_ address: String)
    func openFullPage(of block: UUID)
    /// Keeps the rows of table `table` at the same side scroll.
    func scrolled(table: UUID, to offset: CGFloat)
    func sideScroll(of table: UUID) -> CGFloat
    func askName(title: String, value: String, _ done: @escaping (String) -> Void)
}

class RowCell: UITableViewCell {
    weak var host: RowHost?
    private(set) var row: Row?
    /// The view of the row, inside the side padding of the page.
    let body = UIView()
    private let fill = UIView()
    private var leading: NSLayoutConstraint!
    private var top: NSLayoutConstraint!
    private var bottom: NSLayoutConstraint!

    override init(style: UITableViewCell.CellStyle, reuseIdentifier: String?) {
        super.init(style: style, reuseIdentifier: reuseIdentifier)
        backgroundColor = .clear
        selectionStyle = .none
        fill.backgroundColor = Palette.selection
        fill.layer.cornerRadius = 4
        fill.isHidden = true
        for view in [body, fill] {
            view.translatesAutoresizingMaskIntoConstraints = false
            contentView.addSubview(view)
        }
        fill.isUserInteractionEnabled = false
        leading = body.leadingAnchor.constraint(equalTo: contentView.leadingAnchor)
        top = body.topAnchor.constraint(equalTo: contentView.topAnchor)
        bottom = contentView.bottomAnchor.constraint(equalTo: body.bottomAnchor)
        // The table gives a new cell a height of its own until the first layout.
        bottom.priority = .init(999)
        NSLayoutConstraint.activate([
            leading, top, bottom,
            contentView.trailingAnchor.constraint(
                equalTo: body.trailingAnchor, constant: Metrics.pageSide),
            fill.topAnchor.constraint(equalTo: body.topAnchor),
            fill.bottomAnchor.constraint(equalTo: body.bottomAnchor),
            fill.leadingAnchor.constraint(equalTo: body.leadingAnchor, constant: -4),
            fill.trailingAnchor.constraint(equalTo: body.trailingAnchor, constant: 4),
        ])
    }

    @available(*, unavailable) required init?(coder: NSCoder) { nil }

    /// Shows `row`, if it is not what the cell shows.
    final func show(_ row: Row) {
        guard row != self.row else { return }
        let old = self.row
        self.row = row
        fill.isHidden = !row.selected
        // The selection is also a state for VoiceOver.
        body.accessibilityTraits = row.selected ? .selected : []
        leading.constant = Metrics.pageSide + indent(row)
        let padding = self.padding(row)
        (top.constant, bottom.constant) = (padding.top, padding.bottom)
        update(row, from: old)
        accessibilityElements = spoken
    }

    /// Forgets the row, thus the next `show` draws it again, such as after a new text size.
    final func forget() { row = nil }

    /// Whether the row needs another height than the list gave it.
    final func needsHeight() -> Bool {
        let fitting = contentView.systemLayoutSizeFitting(
            CGSize(width: contentView.bounds.width, height: 0),
            withHorizontalFittingPriority: .required, verticalFittingPriority: .fittingSizeLevel)
        return abs(fitting.height - contentView.bounds.height) > 0.5
    }

    /// Draws `row`. `old` is the row that the cell showed.
    func update(_ row: Row, from old: Row?) {}

    /// The parts that VoiceOver reads, in their order. With `nil`, iOS finds them itself, but it keeps
    /// the old ones when the kind of the row changes.
    var spoken: [Any]? { nil }

    /// The space around the body of `row`.
    func padding(_ row: Row) -> (top: CGFloat, bottom: CGFloat) {
        let look = TextLook(row.kind)
        let padding = Metrics.blockPadding
        return (look.top + padding, look.bottom + padding + Metrics.blockGap)
    }

    /// The text view of block `block` in this row.
    func textView(of block: UUID) -> BlockTextView? { nil }

    /// The text view at `point`, in the coordinates of the cell.
    func textView(at point: CGPoint) -> BlockTextView? { nil }

    private func indent(_ row: Row) -> CGFloat {
        // A deep list keeps half of the page for its text.
        min(CGFloat(row.depth) * Metrics.blockIndent, contentView.bounds.width / 2)
    }
}

extension UIView {
    /// Adds `view` with a space of `insets` to each edge.
    func fill(with view: UIView, insets: UIEdgeInsets = .zero) {
        view.translatesAutoresizingMaskIntoConstraints = false
        addSubview(view)
        NSLayoutConstraint.activate([
            view.topAnchor.constraint(equalTo: topAnchor, constant: insets.top),
            view.leadingAnchor.constraint(equalTo: leadingAnchor, constant: insets.left),
            bottomAnchor.constraint(equalTo: view.bottomAnchor, constant: insets.bottom),
            trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: insets.right),
        ])
    }
}
