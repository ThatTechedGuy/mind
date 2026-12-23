//! What: This file is responsible for the settings that stay on this iPhone: the appearance, and the
//! notes that are open in the sidebar.
//! Why: the user sets them one time. They are not a part of the notes, thus they are not in the
//! database.
//! How: each value goes to `UserDefaults` when it changes. As on the Mac, a note can be open in one
//! section of the sidebar and closed in the other.

import SwiftUI

/// Light, dark, or the same as iOS.
enum Appearance: String, CaseIterable {
    case system = "System"
    case light = "Light"
    case dark = "Dark"

    var scheme: ColorScheme? {
        switch self {
        case .system: nil
        case .light: .light
        case .dark: .dark
        }
    }
}

@Observable
final class Preferences {
    var appearance: Appearance {
        didSet { UserDefaults.standard.set(appearance.rawValue, forKey: "appearance") }
    }
    var openInTree: Set<UUID> {
        didSet { Self.save(openInTree, "openInTree") }
    }
    var openInFavourites: Set<UUID> {
        didSet { Self.save(openInFavourites, "openInFavourites") }
    }

    init() {
        let saved = UserDefaults.standard.string(forKey: "appearance")
        appearance = saved.flatMap(Appearance.init) ?? .system
        openInTree = Self.load("openInTree")
        openInFavourites = Self.load("openInFavourites")
    }

    private static func save(_ ids: Set<UUID>, _ key: String) {
        UserDefaults.standard.set(ids.map(\.uuidString), forKey: key)
    }

    private static func load(_ key: String) -> Set<UUID> {
        let ids = UserDefaults.standard.stringArray(forKey: key) ?? []
        return Set(ids.compactMap(UUID.init))
    }
}
