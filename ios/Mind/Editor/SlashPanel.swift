//! What: This file is responsible for the slash menu: the list of the kinds that match the text after
//! a "/".
//! Why: the user adds a block with a few letters, as on the Mac.
//! How: a small list above the keyboard, because a menu beside the caret would cover the text on an
//! iPhone. The core gives the kinds and their names. A tap picks a kind.

import MindCore
import SwiftUI

final class SlashPanel: UIView {
    private let model = Model()
    private lazy var height = heightAnchor.constraint(equalToConstant: 0)

    @Observable
    fileprivate final class Model {
        var kinds: [KindChoice] = []
    }

    init(pick: @escaping (KindChoice) -> Void) {
        super.init(frame: .zero)
        backgroundColor = Palette.elevated
        layer.cornerRadius = Metrics.radiusLarge
        layer.shadowOpacity = 0.12
        layer.shadowRadius = 12
        layer.shadowOffset = CGSize(width: 0, height: 4)
        fill(with: UIHostingConfiguration { SlashList(model: model, pick: pick) }
            .margins(.all, 0).makeContentView())
        height.isActive = true
    }

    @available(*, unavailable) required init?(coder: NSCoder) { nil }

    func show(_ kinds: [KindChoice]) {
        guard model.kinds != kinds else { return }
        model.kinds = kinds
        let row = max(Metrics.touch, Metrics.scaled(24))
        height.constant = min(CGFloat(kinds.count) * row, Metrics.slashHeight)
    }
}

private struct SlashList: View {
    let model: SlashPanel.Model
    let pick: (KindChoice) -> Void

    var body: some View {
        ScrollView {
            LazyVStack(spacing: 0) {
                ForEach(model.kinds, id: \.self) { kind in
                    Button { pick(kind) } label: {
                        HStack(spacing: 12) {
                            Image(systemName: kind.icon)
                                .foregroundStyle(Color(Palette.secondary))
                                .frame(width: 24)
                                .accessibilityHidden(true)
                            Text(kindName(kind: kind)).foregroundStyle(Color(Palette.primary))
                            Spacer()
                        }
                        .uiFont(.body)
                        .padding(.horizontal, 12)
                        .frame(minHeight: Metrics.touch)
                        .contentShape(.rect)
                    }
                    .buttonStyle(.plain)
                }
            }
        }
        // The best match is the first one, thus a new letter shows the top.
        .id(model.kinds)
    }
}
