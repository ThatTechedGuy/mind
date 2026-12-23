//! What: This file is responsible for the settings: the name of the user, and light or dark.
//! Why: the user can make the app light or dark when iOS is not.
//! How: a form in a sheet. The name goes to the database when the sheet closes, and the appearance
//! changes at once.

import SwiftUI

struct SettingsScreen: View {
    let app: AppModel
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""

    var body: some View {
        @Bindable var preferences = app.preferences
        NavigationStack {
            Form {
                Section("Name") {
                    TextField("Your name", text: $name).textContentType(.name)
                }
                Section("Appearance") {
                    Picker("Appearance", selection: $preferences.appearance) {
                        ForEach(Appearance.allCases, id: \.self) { Text($0.rawValue).tag($0) }
                    }
                    .pickerStyle(.segmented)
                }
            }
            .uiFont(.body)
            .navigationTitle("Settings")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                Button("Done") { dismiss() }
            }
        }
        // A sheet does not follow the scheme of the screen below it.
        .preferredColorScheme(app.preferences.appearance.scheme)
        .onAppear { name = app.name }
        .onDisappear {
            if name != app.name { app.setName(name) }
        }
    }
}
