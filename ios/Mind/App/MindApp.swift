//! What: This file is responsible for the start of the app. It opens the database, and shows the
//! notes or the reason why they do not open.
//! Why: a database of a newer version must stay as it is, thus the app then shows only a message.
//! How: `Session.start` opens the store one time. When the app goes to the background, the app asks
//! iOS for time and saves all the open notes.

import MindCore
import SwiftUI

@main
struct MindApp: App {
    @Environment(\.scenePhase) private var phase
    @State private var session = Session.start()

    var body: some Scene {
        WindowGroup {
            Group {
                switch session {
                case .notes(let app):
                    RootView(app: app)
                        .onChange(of: phase) {
                            if phase == .background { app.saveInBackground() }
                        }
                case .failed(let reason):
                    StartFailure(reason: reason)
                }
            }
            .tint(Color(Palette.accent))
        }
    }
}

/// The result of the start.
enum Session {
    case notes(AppModel)
    case failed(MindError)

    static func start() -> Session {
        do {
            return .notes(AppModel(store: try Store(open: Paths.database.path)))
        } catch {
            return .failed(error as? MindError ?? .database(message: error.localizedDescription))
        }
    }
}

enum Paths {
    /// The database of the notes. A debug build can use another folder, thus a test has its own
    /// notes.
    static var database: URL {
        folder.appending(path: "mind.db")
    }

    private static var folder: URL {
        #if DEBUG
            if let test = ProcessInfo.processInfo.environment["MIND_FOLDER"] {
                return URL(filePath: test)
            }
        #endif
        return .applicationSupportDirectory.appending(path: "Mind")
    }
}

/// The screen of a start that failed.
private struct StartFailure: View {
    let reason: MindError

    var body: some View {
        ContentUnavailableView {
            Label(title, systemImage: "exclamationmark.triangle")
        } description: {
            Text(detail)
        }
        .background(Color(Palette.page))
    }

    private var title: String {
        switch reason {
        case .newerSchema: "Update Mind to open your notes"
        case .database: "Mind could not open your notes"
        }
    }

    private var detail: String {
        switch reason {
        case .newerSchema:
            "A newer version of Mind changed them. This version did not change anything."
        case .database(let message):
            message
        }
    }
}
