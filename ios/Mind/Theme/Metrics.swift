//! What: This file is responsible for the sizes and the fonts of the app.
//! Why: one copy of each value keeps all the views the same. Text must follow the text size that the
//! user sets in iOS (Dynamic Type).
//! How: the values are from the design standard, for the default text size. `scaled` changes a value
//! with the text size. SwiftUI views use the `uiFont` modifier, which draws again after a change.

import SwiftUI

enum Metrics {
    static let pageSide: CGFloat = 24
    static let barHeight: CGFloat = 44
    /// The smallest side of a control that a finger can hit.
    static let touch: CGFloat = 44
    static let radius: CGFloat = 6
    static let radiusLarge: CGFloat = 10
    /// The share of the screen that the sidebar covers, and its largest width in landscape.
    static let sidebarShare: CGFloat = 0.87
    static let sidebarLandscapeWidth: CGFloat = 320
    static let treeIndent: CGFloat = 8
    static let treeLevels = 8
    static let blockIndent: CGFloat = 24
    static let blockPadding: CGFloat = 3
    static let blockGap: CGFloat = 2
    static let cellPadding: CGFloat = 8
    static let codePadding: CGFloat = 16
    static let calloutPadding: CGFloat = 16
    static let dropLine: CGFloat = 3
    static let slashHeight: CGFloat = 260

    static func scaled(_ value: CGFloat) -> CGFloat {
        UIFontMetrics.default.scaledValue(for: value)
    }
}

/// The sizes of the text of the app frame.
enum UIText: CGFloat {
    case small = 12
    case caption = 14
    case body = 16
    case heading = 30
}

extension View {
    /// The system font at `size`, which follows the text size of iOS.
    func uiFont(_ size: UIText, weight: Font.Weight = .regular) -> some View {
        modifier(ScaledFont(size: size, weight: weight))
    }
}

private struct ScaledFont: ViewModifier {
    @ScaledMetric private var scale: CGFloat = 1
    let size: UIText
    let weight: Font.Weight

    func body(content: Content) -> some View {
        content.font(.system(size: size.rawValue * scale, weight: weight))
    }
}
