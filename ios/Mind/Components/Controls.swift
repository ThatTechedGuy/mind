//! What: This file is responsible for the small controls that many screens use: an icon button, a
//! text button, a message for an empty list, and the Undo bar.
//! Why: each of them has the same size, the same colours, and a name for VoiceOver on each screen.
//! How: they draw from their arguments and call back. They do not know the screen that uses them.

import SwiftUI

/// A button with only an icon. `label` is its name for VoiceOver.
struct IconButton: View {
    let icon: String
    let label: String
    let action: () -> Void

    init(_ icon: String, _ label: String, action: @escaping () -> Void) {
        (self.icon, self.label, self.action) = (icon, label, action)
    }

    var body: some View {
        Button(action: action) { IconFace(icon: icon) }
            .accessibilityLabel(label)
    }
}

/// A button with only a text. The frame is in the label, thus the space around the letters takes the
/// touch also.
struct TextButton: View {
    let text: String
    let role: ButtonRole?
    let action: () -> Void

    init(_ text: String, role: ButtonRole? = nil, action: @escaping () -> Void) {
        (self.text, self.role, self.action) = (text, role, action)
    }

    var body: some View {
        Button(role: role, action: action) {
            Text(text)
                .frame(minWidth: Metrics.touch, minHeight: Metrics.touch)
                .contentShape(.rect)
        }
    }
}

/// The look of an icon button, also for a menu.
struct IconFace: View {
    @Environment(\.isEnabled) private var enabled
    let icon: String

    var body: some View {
        Image(systemName: icon)
            .font(.system(size: 18))
            .foregroundStyle(Color(Palette.secondary))
            .opacity(enabled ? 1 : 0.4)
            .frame(width: Metrics.touch, height: Metrics.touch)
            .contentShape(.rect)
    }
}

/// A message in the place of a list with no rows.
struct EmptyMessage: View {
    let text: String

    var body: some View {
        Text(text)
            .uiFont(.body)
            .foregroundStyle(Color(Palette.secondary))
            .multilineTextAlignment(.center)
            .padding(Metrics.pageSide)
            .frame(maxWidth: .infinity)
    }
}

/// The bar that takes the last step back.
struct UndoBar: View {
    let text: String
    let undo: () -> Void

    var body: some View {
        HStack(spacing: 16) {
            Text(text).foregroundStyle(Color(Palette.primary))
            TextButton("Undo", action: undo)
                .fontWeight(.semibold)
                .accessibilityIdentifier("undo-step")
        }
        .uiFont(.body)
        .padding(.horizontal, 16)
        .background(Color(Palette.elevated), in: .rect(cornerRadius: Metrics.radiusLarge))
        .overlay(
            RoundedRectangle(cornerRadius: Metrics.radiusLarge).stroke(Color(Palette.border))
        )
        .shadow(color: .black.opacity(0.08), radius: 12, y: 8)
        .padding(16)
    }
}
