//! What: This file is responsible for the drag of a block, or of a row of a table, to a new place.
//! Why: the user moves a block with a finger, as with the handle on the Mac.
//! How: a long press and a move lift the row. The finger gives the gap between two rows and the depth,
//! and the core gives the depth that the rules let. A line shows that place. A place that the rules
//! refuse shows no line. The core moves the block with its children, and the selected blocks together.

import MindCore
import UIKit

extension EditorController: UITableViewDragDelegate, UITableViewDropDelegate {
    func tableView(
        _ tableView: UITableView, itemsForBeginning session: any UIDragSession, at path: IndexPath
    ) -> [UIDragItem] {
        guard path.section == Self.rows, let cell = table.cellForRow(at: path) as? RowCell,
            let row = cell.row
        else { return [] }
        // A drag in the text that the user edits belongs to the text view.
        if cell.textView(at: session.location(in: cell))?.isFirstResponder == true { return [] }
        let item = UIDragItem(itemProvider: NSItemProvider())
        item.localObject = row.id
        return [item]
    }

    /// The block of the drag, and the place under the finger: the row below the gap and the depth.
    private func drop(
        _ session: any UIDropSession
    ) -> (block: UUID, gap: UInt32, depth: UInt32)? {
        guard let block = session.localDragSession?.items.first?.localObject as? UUID else {
            return nil
        }
        let point = session.location(in: table)
        var gap = editor.rowCount()
        if let path = table.indexPathForRow(at: point) {
            guard path.section == Self.rows else { return (block, 0, 0) }
            let below = point.y > table.rectForRow(at: path).midY
            gap = UInt32(path.row + (below ? 1 : 0))
        }
        let depth = max(0, (point.x - Metrics.pageSide) / Metrics.blockIndent)
        return (block, gap, UInt32(depth))
    }

    func tableView(
        _ tableView: UITableView, dropSessionDidUpdate session: any UIDropSession,
        withDestinationIndexPath path: IndexPath?
    ) -> UITableViewDropProposal {
        guard let (block, gap, depth) = drop(session),
            let legal = editor.dropDepth(block: block, row: gap, depth: depth)
        else {
            dropLine.isHidden = true
            return UITableViewDropProposal(operation: .cancel)
        }
        let y =
            gap < editor.rowCount()
            ? table.rectForRow(at: IndexPath(row: Int(gap), section: Self.rows)).minY
            : table.rect(forSection: Self.rows).maxY
        let x = Metrics.pageSide + CGFloat(legal) * Metrics.blockIndent
        dropLine.frame = CGRect(
            x: x, y: y - Metrics.dropLine / 2,
            width: table.bounds.width - x - Metrics.pageSide, height: Metrics.dropLine)
        dropLine.isHidden = false
        table.bringSubviewToFront(dropLine)
        return UITableViewDropProposal(operation: .move, intent: .unspecified)
    }

    func tableView(
        _ tableView: UITableView,
        performDropWith coordinator: any UITableViewDropCoordinator
    ) {
        dropLine.isHidden = true
        guard let (block, gap, depth) = drop(coordinator.session) else { return }
        show(editor.moveTo(block: block, row: gap, depth: depth))
    }

    func tableView(_ tableView: UITableView, dropSessionDidExit session: any UIDropSession) {
        dropLine.isHidden = true
    }

    func tableView(_ tableView: UITableView, dropSessionDidEnd session: any UIDropSession) {
        dropLine.isHidden = true
    }
}
