//! What: This file is responsible for the row of a block with text: a paragraph, a heading, an item of
//! a list, a to-do, a toggle, a quote, a callout, a code block, and the HTML of an artifact. It also
//! draws a divider.
//! Why: Turn into changes one of these kinds into another while the user types, thus one cell must
//! show all of them and keep the keyboard.
//! How: a marker, such as a bullet or a checkbox, then the text view. A box around them has the fill of
//! a callout or of code. Code has its language above it. A new kind changes the constants of the
//! constraints, and not the views.

import MindCore
import UIKit

final class TextCell: RowCell {
    private lazy var text = BlockTextView(host: host)
    private let box = UIView()
    private let marker = MarkerButton(type: .custom)
    private let bar = UIView()
    private let language = UIButton(type: .system)
    private var markerWidth: NSLayoutConstraint!
    private var markerHeight: NSLayoutConstraint!
    private var inset: (top: NSLayoutConstraint, left: NSLayoutConstraint)!
    private var end: (bottom: NSLayoutConstraint, right: NSLayoutConstraint)!
    private lazy var artifactBar = ArtifactBar()

    /// The views need the host, thus they come with the first row.
    private func build() {
        guard markerWidth == nil else { return }
        box.layer.cornerRadius = Metrics.radius
        bar.backgroundColor = Palette.primary
        language.contentHorizontalAlignment = .leading
        language.showsMenuAsPrimaryAction = true
        marker.addAction(UIAction { [weak self] _ in self?.tapMarker() }, for: .touchUpInside)
        body.fill(with: box)
        for view in [marker, bar, text, language, artifactBar] {
            view.translatesAutoresizingMaskIntoConstraints = false
            box.addSubview(view)
        }
        markerWidth = marker.widthAnchor.constraint(equalToConstant: 0)
        markerHeight = marker.heightAnchor.constraint(equalToConstant: 24)
        inset = (
            text.topAnchor.constraint(equalTo: box.topAnchor),
            marker.leadingAnchor.constraint(equalTo: box.leadingAnchor)
        )
        end = (
            box.bottomAnchor.constraint(equalTo: text.bottomAnchor),
            box.trailingAnchor.constraint(equalTo: text.trailingAnchor)
        )
        NSLayoutConstraint.activate([
            markerWidth, markerHeight, inset.top, inset.left, end.bottom, end.right,
            marker.topAnchor.constraint(equalTo: text.topAnchor),
            text.leadingAnchor.constraint(equalTo: marker.trailingAnchor),
            bar.leadingAnchor.constraint(equalTo: box.leadingAnchor),
            bar.topAnchor.constraint(equalTo: box.topAnchor),
            bar.bottomAnchor.constraint(equalTo: box.bottomAnchor),
            bar.widthAnchor.constraint(equalToConstant: 3),
            language.leadingAnchor.constraint(equalTo: box.leadingAnchor, constant: 12),
            language.topAnchor.constraint(equalTo: box.topAnchor),
            language.heightAnchor.constraint(equalToConstant: 36),
            artifactBar.leadingAnchor.constraint(equalTo: box.leadingAnchor, constant: 8),
            artifactBar.trailingAnchor.constraint(equalTo: box.trailingAnchor, constant: -8),
            artifactBar.topAnchor.constraint(equalTo: box.topAnchor),
            artifactBar.heightAnchor.constraint(equalToConstant: Metrics.touch),
        ])
    }

    override func textView(of block: UUID) -> BlockTextView? { row?.id == block ? text : nil }

    override func textView(at point: CGPoint) -> BlockTextView? {
        row?.kind == .divider ? nil : text
    }

    override func update(_ row: Row, from old: Row?) {
        build()
        let look = TextLook(row.kind)
        let divider = row.kind == .divider
        text.isHidden = divider
        text.show(row.text, of: row.id, look: look, name: row.kind.name)
        showMarker(row, look)
        showBox(row)
        // The line of a divider is in the middle of one line of text.
        divider ? drawDivider(look) : line?.removeFromSuperlayer()
    }

    override var spoken: [UIView] {
        [marker, language, artifactBar, text].filter { view in
            !view.isHidden && (view !== marker || marker.isAccessibilityElement)
        }
    }

    private func showMarker(_ row: Row, _ look: TextLook) {
        var width: CGFloat = 24
        var icon: String?
        var title: String?
        var size = look.size
        var tint = Palette.primary
        marker.accessibilityValue = nil
        marker.isUserInteractionEnabled = false
        marker.isAccessibilityElement = false
        switch row.kind {
        case .bullet:
            title = ["•", "◦", "▪"][Int(row.depth % 3)]
            size = 24
        case .numbered(let number):
            title = "\(number)."
        case .callout:
            title = "💡"
            size = 20
            width = 32
        case .todo(let checked):
            icon = checked ? "checkmark.square.fill" : "square"
            tint = checked ? Palette.accent : Palette.secondary
            size = 16
            marker.accessibilityValue = checked ? "Done" : "Not done"
        case .toggle(let open), .heading(_, .some(let open)):
            icon = open ? "chevron.down" : "chevron.right"
            tint = Palette.secondary
            size = 12
            marker.accessibilityValue = open ? "Open" : "Closed"
        case .quote:
            // The line of the quote and the space after it.
            width = 17
        case .paragraph, .heading, .divider, .code, .tabs, .image, .artifact, .table, .tableRow:
            width = 0
        }
        if icon != nil {
            marker.isUserInteractionEnabled = true
            marker.isAccessibilityElement = true
            if case .todo = row.kind {
                marker.accessibilityLabel = "Check"
            } else {
                marker.accessibilityLabel = "Toggle"
            }
        }
        let font = UIFont.systemFont(ofSize: Metrics.scaled(size))
        let image = icon.flatMap {
            UIImage(systemName: $0, withConfiguration: UIImage.SymbolConfiguration(font: font))
        }
        marker.setImage(image?.withRenderingMode(.alwaysTemplate), for: .normal)
        marker.setTitle(title, for: .normal)
        marker.setTitleColor(tint, for: .normal)
        marker.titleLabel?.font = font
        marker.tintColor = tint
        // The space of a checkbox is between it and the text.
        if case .todo = row.kind {
            marker.contentHorizontalAlignment = .leading
        } else {
            marker.contentHorizontalAlignment = .center
        }
        bar.isHidden = row.kind != .quote
        // A long number, such as "1000.", needs more room.
        let needed = title.map { ($0 as NSString).size(withAttributes: [.font: look.font]).width + 6 }
        markerWidth.constant = width == 0 ? 0 : max(Metrics.scaled(width), needed ?? 0)
        markerHeight.constant = look.lineHeight
    }

    private func showBox(_ row: Row) {
        var insets = UIEdgeInsets.zero
        var fill: UIColor?
        language.isHidden = true
        artifactBar.isHidden = true
        switch row.kind {
        case .callout(let colour):
            fill = Palette.fill(colour)
            let padding = Metrics.calloutPadding
            insets = UIEdgeInsets(top: padding, left: 12, bottom: padding, right: padding)
        case .code(let name, let picked):
            fill = Palette.fill(.gray)
            let padding = Metrics.codePadding
            insets = UIEdgeInsets(top: 36, left: padding, bottom: padding, right: padding)
            showLanguage(name, picked: picked, of: row.id)
        case .artifact(let page, let internet, _):
            fill = Palette.fill(.gray)
            let padding = Metrics.codePadding
            insets = UIEdgeInsets(top: 52, left: padding, bottom: padding, right: padding)
            artifactBar.isHidden = false
            artifactBar.show(block: row.id, page: page, internet: internet, host: host)
        default:
            break
        }
        box.backgroundColor = fill
        (inset.top.constant, inset.left.constant) = (insets.top, insets.left)
        (end.bottom.constant, end.right.constant) = (insets.bottom, insets.right)
    }

    private func showLanguage(_ name: String?, picked: Bool, of block: UUID) {
        language.isHidden = false
        var look = UIButton.Configuration.plain()
        look.title = name ?? "Plain text"
        look.baseForegroundColor = Palette.secondary
        look.contentInsets = .init(top: 0, leading: 4, bottom: 0, trailing: 4)
        look.titleTextAttributesTransformer = .init { attributes in
            var new = attributes
            new.font = .systemFont(ofSize: Metrics.scaled(12))
            return new
        }
        language.configuration = look
        language.accessibilityLabel = "Language"
        language.accessibilityValue = look.title
        let pick = { [weak self] (title: String, new: String?, on: Bool) in
            UIAction(title: title, state: on ? .on : .off) { _ in
                guard let host = self?.host else { return }
                host.show(host.editor.setLanguage(block: block, name: new))
            }
        }
        language.menu = UIMenu(children: [
            UIDeferredMenuElement.uncached { done in
                done(
                    [pick("Auto-detect", nil, !picked)]
                        + languages().map { pick($0, $0, picked && $0 == name) })
            }
        ])
    }

    private func tapMarker() {
        guard let host, let row else { return }
        if case .todo = row.kind {
            host.show(host.editor.toggleCheck(block: row.id))
        } else {
            host.show(host.editor.toggleOpen(block: row.id))
        }
    }

    // MARK: Divider

    private var line: CALayer?

    private func drawDivider(_ look: TextLook) {
        let line = self.line ?? CALayer()
        self.line = line
        box.layer.addSublayer(line)
        setNeedsLayout()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        guard let line, line.superlayer != nil else { return }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        line.backgroundColor = Palette.divider.resolvedColor(with: traitCollection).cgColor
        line.frame = CGRect(x: 0, y: body.bounds.midY, width: body.bounds.width, height: 1)
        CATransaction.commit()
    }
}

/// A checkbox or a chevron. It is as small as the text, but a finger can also hit the margin beside
/// it. It does not take a tap on the first letter of the text.
private final class MarkerButton: UIButton {
    override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
        bounds.inset(by: UIEdgeInsets(top: -4, left: -20, bottom: -4, right: 0)).contains(point)
    }
}

extension RowKind {
    /// The name of the kind for VoiceOver.
    var name: String {
        switch self {
        case .paragraph: "Text"
        case .heading(let level, _): "Heading \(level)"
        case .bullet: "Bulleted list"
        case .numbered(let number): "Item \(number)"
        case .todo(let checked): checked ? "To-do, done" : "To-do"
        case .toggle: "Toggle"
        case .quote: "Quote"
        case .divider: "Divider"
        case .code: "Code"
        case .callout: "Callout"
        case .tabs: "Tabs"
        case .image: "Image"
        case .artifact: "HTML"
        case .table: "Table"
        case .tableRow: "Table row"
        }
    }
}
