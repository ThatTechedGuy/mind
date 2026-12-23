//! What: This file is responsible for the rows of a picture and of the live page of an artifact.
//! Why: both have a size that the user drags, and no text to edit.
//! How: `SizedCell` has the frame of the content and its handle. The size changes under the finger, and
//! the core gets it one time, when the finger goes up. A picture loads when its row comes on the
//! screen. A web page lives only while its row is on the screen, because each one is a process.

import MindCore
import UIKit

class SizedCell: RowCell {
    let frameView = UIView()
    fileprivate let handle = ResizeHandle()
    private var startSize: CGFloat?

    /// Whether the handle is at the right edge and changes the width. Else it changes the height.
    var dragsWidth: Bool { true }
    /// The size of the frame now, in points.
    var size: CGFloat { 0 }
    /// Gives the frame the size of the finger.
    func resize(to size: CGFloat) {}

    /// Adds the handle to the edge of `frameView`.
    func addHandle(_ name: String) {
        let grip = UIView()
        // Dark with a light edge, thus it shows on each picture.
        grip.backgroundColor = UIColor.black.withAlphaComponent(0.6)
        grip.layer.borderColor = UIColor.white.withAlphaComponent(0.8).cgColor
        grip.layer.borderWidth = 1
        grip.layer.cornerRadius = 3
        grip.translatesAutoresizingMaskIntoConstraints = false
        handle.translatesAutoresizingMaskIntoConstraints = false
        handle.addSubview(grip)
        body.addSubview(handle)
        let (long, short): (CGFloat, CGFloat) = (40, 6)
        NSLayoutConstraint.activate([
            handle.widthAnchor.constraint(equalToConstant: dragsWidth ? 28 : 64),
            handle.heightAnchor.constraint(equalToConstant: dragsWidth ? 64 : 28),
            grip.widthAnchor.constraint(equalToConstant: dragsWidth ? short : long),
            grip.heightAnchor.constraint(equalToConstant: dragsWidth ? long : short),
            grip.centerXAnchor.constraint(equalTo: handle.centerXAnchor),
            grip.centerYAnchor.constraint(equalTo: handle.centerYAnchor),
            dragsWidth
                ? handle.trailingAnchor.constraint(equalTo: frameView.trailingAnchor)
                : handle.bottomAnchor.constraint(equalTo: frameView.bottomAnchor),
            dragsWidth
                ? handle.centerYAnchor.constraint(equalTo: frameView.centerYAnchor)
                : handle.centerXAnchor.constraint(equalTo: frameView.centerXAnchor),
        ])
        handle.addGestureRecognizer(UIPanGestureRecognizer(target: self, action: #selector(pan)))
        handle.isAccessibilityElement = true
        handle.accessibilityLabel = name
        handle.accessibilityTraits = .adjustable
        handle.adjust = { [weak self] part in
            guard let self else { return }
            save(size: size * (1 + part))
        }
    }

    @objc private func pan(_ gesture: UIPanGestureRecognizer) {
        let moved = gesture.translation(in: contentView)
        let distance = dragsWidth ? moved.x : moved.y
        switch gesture.state {
        case .began:
            startSize = size
        case .changed:
            guard let startSize else { return }
            resize(to: startSize + distance)
            host?.heightChanged()
        case .ended:
            guard let startSize else { return }
            self.startSize = nil
            save(size: startSize + distance)
        default:
            // A cancelled drag gives the old size back.
            if let startSize { resize(to: startSize) }
            startSize = nil
            host?.heightChanged()
        }
    }

    private func save(size: CGFloat) {
        guard let host, let row else { return }
        host.show(host.editor.setSize(block: row.id, size: Float(size)))
    }
}

/// The handle of a size. With VoiceOver, a swipe up or down changes the size by a tenth.
fileprivate final class ResizeHandle: UIView {
    var adjust: ((CGFloat) -> Void)?

    override func accessibilityIncrement() { adjust?(0.1) }
    override func accessibilityDecrement() { adjust?(-0.1) }
}

final class ImageCell: SizedCell {
    private let picture = UIImageView()
    private let add = UIButton(type: .system)
    private var width: NSLayoutConstraint!
    private var ratio: NSLayoutConstraint?
    private var loading: Task<Void, Never>?

    override var size: CGFloat { frameView.bounds.width }

    override func resize(to size: CGFloat) {
        width.constant = size
        layoutIfNeeded()
    }

    private func build() {
        guard width == nil else { return }
        frameView.backgroundColor = Palette.hover
        frameView.layer.cornerRadius = Metrics.radius
        frameView.clipsToBounds = true
        frameView.translatesAutoresizingMaskIntoConstraints = false
        body.addSubview(frameView)
        frameView.fill(with: picture)
        // The width of the block sets the size, and not the pixels of the picture.
        for axis in [NSLayoutConstraint.Axis.horizontal, .vertical] {
            picture.setContentCompressionResistancePriority(.defaultLow, for: axis)
            picture.setContentHuggingPriority(.init(1), for: axis)
        }
        picture.isAccessibilityElement = true
        picture.accessibilityTraits = .image
        picture.accessibilityLabel = "Image"
        var look = UIButton.Configuration.plain()
        look.title = "Add an image"
        look.image = UIImage(systemName: "photo")
        look.imagePadding = 8
        look.baseForegroundColor = Palette.secondary
        look.background.backgroundColor = Palette.hover
        add.configuration = look
        add.contentHorizontalAlignment = .leading
        add.addAction(
            UIAction { [weak self] _ in
                guard let self, let row else { return }
                host?.pickPicture(for: row.id, from: add)
            }, for: .touchUpInside)
        body.fill(with: add)
        width = frameView.widthAnchor.constraint(equalToConstant: 100)
        width.priority = .defaultHigh
        let bottom = body.bottomAnchor.constraint(equalTo: frameView.bottomAnchor)
        NSLayoutConstraint.activate([
            width, bottom,
            frameView.topAnchor.constraint(equalTo: body.topAnchor),
            frameView.leadingAnchor.constraint(equalTo: body.leadingAnchor),
            frameView.trailingAnchor.constraint(lessThanOrEqualTo: body.trailingAnchor),
            frameView.widthAnchor.constraint(greaterThanOrEqualToConstant: 48),
        ])
        addHandle("Width of the image")
    }

    override func update(_ row: Row, from old: Row?) {
        build()
        guard case .image(let asset, let shown, let height) = row.kind else { return }
        add.isHidden = asset != nil
        ratio?.isActive = false
        ratio =
            asset == nil
            ? frameView.heightAnchor.constraint(equalToConstant: Metrics.touch)
            : frameView.heightAnchor.constraint(
                equalTo: frameView.widthAnchor, multiplier: CGFloat(height))
        ratio?.isActive = true
        frameView.isHidden = asset == nil
        handle.isHidden = asset == nil
        width.constant = CGFloat(shown)
        load(asset)
    }

    override var spoken: [UIView] { add.isHidden ? [picture, handle] : [add] }

    private func load(_ asset: UUID?) {
        loading?.cancel()
        picture.image = asset.flatMap { host?.pictures.cached($0) }
        guard let asset, picture.image == nil, let pictures = host?.pictures else { return }
        loading = Task { [weak self] in
            let image = try? await pictures.load(asset)
            guard !Task.isCancelled, let self else { return }
            picture.image = image
            picture.contentMode = image == nil ? .center : .scaleToFill
            if image == nil { picture.image = UIImage(systemName: "exclamationmark.triangle") }
        }
    }
}

final class ArtifactCell: SizedCell {
    private let bar = ArtifactBar()
    private var page: ArtifactPage?
    private var height: NSLayoutConstraint!

    override var dragsWidth: Bool { false }
    override var size: CGFloat { height.constant }

    override func resize(to size: CGFloat) {
        height.constant = max(size, 80)
    }

    private func build() {
        guard height == nil else { return }
        frameView.layer.cornerRadius = Metrics.radius
        frameView.layer.borderWidth = 1
        frameView.clipsToBounds = true
        for view in [bar, frameView] {
            view.translatesAutoresizingMaskIntoConstraints = false
            body.addSubview(view)
        }
        height = frameView.heightAnchor.constraint(equalToConstant: 400)
        NSLayoutConstraint.activate([
            height,
            bar.topAnchor.constraint(equalTo: body.topAnchor),
            bar.leadingAnchor.constraint(equalTo: body.leadingAnchor),
            bar.trailingAnchor.constraint(equalTo: body.trailingAnchor),
            bar.heightAnchor.constraint(equalToConstant: Metrics.touch),
            frameView.topAnchor.constraint(equalTo: bar.bottomAnchor, constant: 4),
            frameView.leadingAnchor.constraint(equalTo: body.leadingAnchor),
            frameView.trailingAnchor.constraint(equalTo: body.trailingAnchor),
            body.bottomAnchor.constraint(equalTo: frameView.bottomAnchor),
        ])
        addHandle("Height of the page")
    }

    override func update(_ row: Row, from old: Row?) {
        build()
        guard case .artifact(_, let internet, let shown) = row.kind else { return }
        bar.show(block: row.id, page: true, internet: internet, host: host)
        height.constant = CGFloat(shown)
        if old?.id != row.id { dropPage() }
        showPage()
    }

    override var spoken: [UIView] { [bar, frameView, handle] }

    /// Makes the web view when the row comes on the screen.
    func showPage() {
        guard let row, case .artifact(_, let internet, _) = row.kind else { return }
        let page = self.page ?? ArtifactPage()
        if self.page == nil {
            self.page = page
            frameView.fill(with: page)
        }
        page.show(row.text.text, internet: internet)
        frameView.layer.borderColor = Palette.border.resolvedColor(with: traitCollection).cgColor
    }

    /// Removes the web view when the row leaves the screen.
    func dropPage() {
        page?.removeFromSuperview()
        page = nil
    }
}
