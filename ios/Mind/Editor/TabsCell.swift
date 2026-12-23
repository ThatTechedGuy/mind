//! What: This file is responsible for the row of a tabs block: the names of the tabs, and a button for
//! a new tab.
//! Why: the blocks of only one tab show below the row, and the names choose it.
//! How: a row of buttons that scrolls sideways. A tap shows a tab. A long press on a name has Rename
//! and Delete. The active name has a line under it.

import MindCore
import UIKit

final class TabsCell: RowCell {
    private let scroll = UIScrollView()
    private let names = UIStackView()
    private let line = UIView()

    override init(style: UITableViewCell.CellStyle, reuseIdentifier: String?) {
        super.init(style: style, reuseIdentifier: reuseIdentifier)
        line.backgroundColor = Palette.divider
        scroll.showsHorizontalScrollIndicator = false
        line.translatesAutoresizingMaskIntoConstraints = false
        body.addSubview(line)
        body.fill(with: scroll)
        scroll.fill(with: names)
        NSLayoutConstraint.activate([
            line.leadingAnchor.constraint(equalTo: body.leadingAnchor),
            line.trailingAnchor.constraint(equalTo: body.trailingAnchor),
            line.bottomAnchor.constraint(equalTo: body.bottomAnchor),
            line.heightAnchor.constraint(equalToConstant: 1),
            names.heightAnchor.constraint(equalTo: scroll.heightAnchor),
            names.heightAnchor.constraint(greaterThanOrEqualToConstant: Metrics.touch),
        ])
    }

    override var spoken: [UIView] { names.arrangedSubviews }

    override func update(_ row: Row, from old: Row?) {
        guard case .tabs(let titles, let active) = row.kind else { return }
        names.arrangedSubviews.forEach { $0.removeFromSuperview() }
        for (index, title) in titles.enumerated() {
            names.addArrangedSubview(
                button(title, UInt32(index), of: row.id, active: index == active))
        }
        let add = UIButton(
            type: .system,
            primaryAction: UIAction(image: UIImage(systemName: "plus")) { [weak self] _ in
                self?.change { $0.addTab(block: row.id) }
            })
        add.tintColor = Palette.secondary
        add.accessibilityLabel = "New tab"
        add.widthAnchor.constraint(equalToConstant: Metrics.touch).isActive = true
        names.addArrangedSubview(add)
    }

    private func button(_ title: String, _ tab: UInt32, of block: UUID, active: Bool) -> UIButton {
        var look = UIButton.Configuration.plain()
        look.title = title.isEmpty ? "Untitled" : title
        look.baseForegroundColor = active ? Palette.primary : Palette.secondary
        look.contentInsets = .init(top: 4, leading: 8, bottom: 4, trailing: 8)
        look.titleTextAttributesTransformer = .init { attributes in
            var new = attributes
            new.font = .systemFont(ofSize: Metrics.scaled(16))
            return new
        }
        let button = UIButton(
            configuration: look,
            primaryAction: UIAction { [weak self] _ in
                self?.change { $0.pickTab(block: block, tab: tab) }
            })
        button.accessibilityTraits = active ? [.button, .selected] : .button
        if active {
            let mark = UIView()
            mark.backgroundColor = Palette.primary
            mark.translatesAutoresizingMaskIntoConstraints = false
            button.addSubview(mark)
            NSLayoutConstraint.activate([
                mark.leadingAnchor.constraint(equalTo: button.leadingAnchor, constant: 8),
                mark.trailingAnchor.constraint(equalTo: button.trailingAnchor, constant: -8),
                mark.bottomAnchor.constraint(equalTo: button.bottomAnchor),
                mark.heightAnchor.constraint(equalToConstant: 2),
            ])
        }
        // With a menu and an action, a tap does the action and a long press shows the menu.
        button.menu = UIMenu(children: [
            UIAction(title: "Rename", image: UIImage(systemName: "pencil")) { [weak self] _ in
                self?.host?.askName(title: "Name of the tab", value: title) { name in
                    self?.change { $0.renameTab(block: block, tab: tab, name: name) }
                }
            },
            UIAction(
                title: "Delete", image: UIImage(systemName: "trash"), attributes: .destructive
            ) { [weak self] _ in
                self?.change { $0.removeTab(block: block, tab: tab) }
            },
        ])
        return button
    }

    private func change(_ action: (Editor) -> Change) {
        guard let host else { return }
        host.show(action(host.editor))
    }
}
