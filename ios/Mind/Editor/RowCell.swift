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
    var pictures: Pictures { get }
    /// Does one action of the user on the note, and shows what it changed.
    func act(_ action: (Editor) -> Change)
    /// Tells the list that the height of a row changed.
    func heightChanged()
    func pickPicture(for block: UUID, from view: UIView)
    func openLink(_ address: String)
    func openFullPage(of block: UUID)
    /// The commands on block `id` for VoiceOver, which has no long press and no drag.
    func actions(on id: UUID) -> [UIAccessibilityCustomAction]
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
        leading.constant = Metrics.pageSide + indent(row)
        let padding = self.padding(row)
        (top.constant, bottom.constant) = (padding.top, padding.bottom)
        update(row, from: old)
        accessibilityElements = spoken
        for view in spoken {
            if row.selected {
                view.accessibilityTraits.insert(.selected)
            } else if old?.selected == true {
                view.accessibilityTraits.subtract(.selected)
            }
            view.accessibilityCustomActionsBlock = { [weak self, weak view] in
                self?.actions(of: view)
            }
        }
    }

    /// The commands of VoiceOver on the part `view` of the row.
    private func actions(of view: UIView?) -> [UIAccessibilityCustomAction]? {
        guard let host, let row else { return nil }
        let links = (view as? BlockTextView)?.links ?? []
        return links.map { link in
            UIAccessibilityCustomAction(name: "Open \(link.text)") { [weak host] _ in
                host?.openLink(link.address)
                return true
            }
        } + host.actions(on: row.id)
    }

    /// Forgets the row, thus the next `show` draws it again, such as after a new text size.
    final func forget() { row = nil }

    override func systemLayoutSizeFitting(
        _ size: CGSize, withHorizontalFittingPriority horizontal: UILayoutPriority,
        verticalFittingPriority vertical: UILayoutPriority
    ) -> CGSize {
        // A text view tells its height for the width that it has now. In a used cell, that is the
        // width of the text of an older row.
        bounds.size.width = size.width
        layoutIfNeeded()
        return super.systemLayoutSizeFitting(
            size, withHorizontalFittingPriority: horizontal, verticalFittingPriority: vertical)
    }

    /// Whether the row needs another height than the list gave it.
    final func needsHeight() -> Bool {
        let fitting = systemLayoutSizeFitting(
            CGSize(width: contentView.bounds.width, height: 0),
            withHorizontalFittingPriority: .required, verticalFittingPriority: .fittingSizeLevel)
        return abs(fitting.height - contentView.bounds.height) > 0.5
    }

    /// Draws `row`. `old` is the row that the cell showed.
    func update(_ row: Row, from old: Row?) {}

    /// The parts that VoiceOver reads, in their order. iOS can find them itself, but then it does not
    /// see a part that shows later.
    var spoken: [UIView] { [body] }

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
    /// The row that has this view in it.
    var rowCell: RowCell? { superview as? RowCell ?? superview?.rowCell }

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
