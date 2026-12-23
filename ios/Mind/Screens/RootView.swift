//! What: This file is responsible for the layout of the app: the open page or the Library, the bar
//! above it, the sidebar over it, the Undo bar, and the alerts.
//! Why: an iPhone shows one page at a time, and the sidebar slides over it, as in Notion.
//! How: a stack. The sidebar covers 87% of the width, and a tap beside it closes it. While it shows,
//! VoiceOver does not read the page behind it. The search and the settings are sheets.

import MindCore
import SwiftUI

struct RootView: View {
    @Bindable var app: AppModel
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var sheet: Sheet?

    enum Sheet: Identifiable {
        case search, settings
        var id: Self { self }
    }

    var body: some View {
        GeometryReader { screen in
            let landscape = screen.size.width > screen.size.height
            let share = screen.size.width * Metrics.sidebarShare
            let width = landscape ? min(share, Metrics.sidebarLandscapeWidth) : share
            ZStack(alignment: .leading) {
                VStack(spacing: 0) {
                    PageBar(app: app)
                    content
                }
                .accessibilityHidden(app.showsSidebar)
                if app.showsSidebar {
                    Color(Palette.backdrop)
                        .ignoresSafeArea()
                        .onTapGesture { app.showsSidebar = false }
                        .accessibilityLabel("Close the sidebar")
                        .accessibilityAddTraits(.isButton)
                        .transition(.opacity)
                    Sidebar(app: app, sheet: $sheet)
                        .frame(width: width)
                        .background(Color(Palette.sidebar).ignoresSafeArea())
                        .transition(.move(edge: .leading))
                }
            }
            .animation(reduceMotion ? nil : .easeOut(duration: 0.2), value: app.showsSidebar)
        }
        .background(Color(Palette.page).ignoresSafeArea())
        // The keyboard belongs to the page, and would cover half of the sidebar.
        .onChange(of: app.showsSidebar) {
            UIApplication.shared.sendAction(
                #selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
        }
        .overlay(alignment: .bottom) {
            if let text = app.undoText {
                UndoBar(text: text) { app.undo() }
            }
        }
        .sheet(item: $sheet) { sheet in
            switch sheet {
            case .search: SearchScreen(app: app)
            case .settings: SettingsScreen(app: app)
            }
        }
        .alert(
            app.failure?.title ?? "",
            isPresented: Binding(get: { app.failure != nil }, set: { _ in app.failure = nil })
        ) {
            Button("OK") {}
        } message: {
            Text(app.failure?.message ?? "")
        }
        .preferredColorScheme(app.preferences.appearance.scheme)
    }

    @ViewBuilder private var content: some View {
        switch app.place {
        case .library:
            LibraryScreen(app: app)
        case .page:
            if let note = app.note {
                PageView(app: app, note: note).id(note.id).ignoresSafeArea(edges: .bottom)
            } else {
                ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
    }
}
