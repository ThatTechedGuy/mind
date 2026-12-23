//! What: This file is responsible for the colours of the app, in light and in dark.
//! Why: the design standard gives each colour one name. A view uses the name, and never a value.
//! How: each colour is a dynamic `UIColor`, thus iOS draws it again when the appearance changes. The
//! content colours and the colours of code follow the enums of the core, with no `default` case.

import MindCore
import SwiftUI

enum Palette {
    static let page = pair(0xFFFFFF, 0x191919)
    static let sidebar = pair(0xFBFBFA, 0x202020)
    static let elevated = pair(0xFFFFFF, 0x252525)
    static let hover = pair(0x211B17, 0xFFFFFF, 0.05, 0.055)
    static let sidebarSelected = pair(0x000000, 0xFFFFFF, 0.03, 0.05)
    static let selection = pair(0x2383E2, 0x2383E2, 0.28, 0.4)
    static let backdrop = pair(0x0F0F0F, 0x0F0F0F, 0.6, 0.8)
    static let primary = pair(0x2C2C2B, 0xF0EFED)
    static let secondary = pair(0x7D7A75, 0xADA9A3)
    static let tertiary = pair(0x37352F, 0x7D7A75, 0.4, 1)
    static let divider = pair(0x37352F, 0xFFFFFF, 0.09, 0.094)
    static let border = pair(0xE6E5E3, 0x383836)
    static let accent = pair(0x2383E2, 0x2383E2)
    static let red = pair(0xCF5148, 0xCF5148)

    /// The colour of a text, or `nil` for the colour of its block.
    static func text(_ colour: TextColour) -> UIColor? {
        switch colour {
        case .default: nil
        case .gray: hex(0x7D7A75)
        case .brown: hex(0x9F765A)
        case .orange: hex(0xD27B2D)
        case .yellow: hex(0xCB9434)
        case .green: hex(0x50946E)
        case .blue: hex(0x387DC9)
        case .purple: hex(0x9A6BB4)
        case .pink: hex(0xC14C8A)
        case .red: red
        }
    }

    /// The translucent fill behind a text or a block, or `nil` for no fill.
    static func fill(_ colour: TextColour) -> UIColor? {
        switch colour {
        case .default: nil
        case .gray: pair(0x2A1C00, 0xFFFFEB, 0.07, 0.1)
        case .brown: pair(0x8B2E00, 0xFFB181, 0.086, 0.191)
        case .orange: pair(0xE06501, 0xFF934B, 0.129, 0.278)
        case .yellow: pair(0xD3A800, 0xFFCD4B, 0.137, 0.239)
        case .green: pair(0x00642D, 0x6CFFAC, 0.09, 0.156)
        case .blue: pair(0x007CD7, 0x439BFF, 0.094, 0.239)
        case .purple: pair(0x6600B2, 0xC87DFF, 0.078, 0.2)
        case .pink: pair(0xC5005D, 0xFF67B1, 0.086, 0.23)
        case .red: pair(0xDF1600, 0xFF685C, 0.094, 0.239)
        }
    }

    /// The colour of a part of a code block: the colours of the GitHub themes, as on the Mac.
    static func code(_ token: CodeToken) -> UIColor {
        switch token {
        case .keyword: pair(0xCF222E, 0xFF7B72)
        case .type: pair(0x953800, 0xFFA657)
        case .constant, .number, .property, .attribute: pair(0x0550AE, 0x79C0FF)
        case .text: pair(0x0A3069, 0xA5D6FF)
        case .comment: pair(0x6E7781, 0x8B949E)
        case .function: pair(0x8250DF, 0xD2A8FF)
        case .tag: pair(0x116329, 0x7EE787)
        }
    }

    private static func hex(_ value: Int, _ alpha: CGFloat = 1) -> UIColor {
        UIColor(
            red: CGFloat(value >> 16 & 0xFF) / 255,
            green: CGFloat(value >> 8 & 0xFF) / 255,
            blue: CGFloat(value & 0xFF) / 255,
            alpha: alpha)
    }

    private static func pair(
        _ light: Int, _ dark: Int, _ lightAlpha: CGFloat = 1, _ darkAlpha: CGFloat = 1
    ) -> UIColor {
        let (light, dark) = (hex(light, lightAlpha), hex(dark, darkAlpha))
        return UIColor { $0.userInterfaceStyle == .dark ? dark : light }
    }
}

extension Color {
    /// The colour `name` of the palette, such as `Color(\.accent)`.
    init(_ colour: UIColor) {
        self.init(uiColor: colour)
    }
}
