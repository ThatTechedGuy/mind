//! What: This file is responsible for a new picture in a note, and for the full view of an artifact.
//! Why: a picture comes from the photos, from the files, or from the clipboard, and all three must
//! save it in the same way.
//! How: the pickers of iOS give only the picture that the user picked, thus Mind needs no access to
//! the photos. The core saves the bytes first. Then the block gets the picture. A failure shows an
//! alert and changes no block. The full view shows the page of the artifact over the screen.

import MindCore
import PhotosUI
import UIKit

extension EditorController: PHPickerViewControllerDelegate, UIDocumentPickerDelegate {
    func pickPicture(for block: UUID, from view: UIView) {
        pictureTarget = block
        let sheet = UIAlertController(title: nil, message: nil, preferredStyle: .actionSheet)
        sheet.addAction(
            UIAlertAction(title: "Photos", style: .default) { [weak self] _ in
                var configuration = PHPickerConfiguration()
                configuration.filter = .images
                let picker = PHPickerViewController(configuration: configuration)
                picker.delegate = self
                self?.present(picker, animated: true)
            })
        sheet.addAction(
            UIAlertAction(title: "Files", style: .default) { [weak self] _ in
                let picker = UIDocumentPickerViewController(forOpeningContentTypes: [.image])
                picker.delegate = self
                self?.present(picker, animated: true)
            })
        if UIPasteboard.general.hasImages {
            sheet.addAction(
                UIAlertAction(title: "Paste", style: .default) { [weak self] _ in
                    self?.add(UIPasteboard.general.image?.pngData())
                })
        }
        sheet.addAction(UIAlertAction(title: "Cancel", style: .cancel))
        sheet.popoverPresentationController?.sourceView = view
        present(sheet, animated: true)
    }

    func pastePicture(_ picture: Data, in view: BlockTextView) {
        pictureTarget = view.block
        add(picture)
    }

    func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
        picker.dismiss(animated: true)
        guard let provider = results.first?.itemProvider else { return }
        _ = provider.loadDataRepresentation(for: .image) { [weak self] bytes, error in
            Task { @MainActor in
                if let error { self?.app.show(error, title: Self.notAdded) }
                self?.add(bytes)
            }
        }
    }

    func documentPicker(_ picker: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        guard let url = urls.first else { return }
        let allowed = url.startAccessingSecurityScopedResource()
        defer { if allowed { url.stopAccessingSecurityScopedResource() } }
        do {
            add(try Data(contentsOf: url))
        } catch {
            app.show(error, title: Self.notAdded)
        }
    }

    private static let notAdded = "Mind could not add the picture"

    /// Saves the picture `bytes`, and gives it to the block that asked for it.
    private func add(_ bytes: Data?) {
        guard let bytes, let block = pictureTarget else { return }
        pictureTarget = nil
        app.run(Self.notAdded) { [self] in
            let picture = try await pictures.add(bytes)
            show(editor.placePicture(block: block, picture: picture))
        }
    }

    // MARK: Full view

    func openFullPage(of block: UUID) {
        guard let row = (table.visibleCells.compactMap { ($0 as? RowCell)?.row }).first(where: { $0.id == block }),
            case .artifact(_, let internet, _) = row.kind
        else { return }
        let page = ArtifactPage()
        let screen = UIViewController()
        screen.view.backgroundColor = Palette.page
        page.translatesAutoresizingMaskIntoConstraints = false
        screen.view.addSubview(page)
        let safe = screen.view.safeAreaLayoutGuide
        NSLayoutConstraint.activate([
            page.topAnchor.constraint(equalTo: safe.topAnchor),
            page.leadingAnchor.constraint(equalTo: safe.leadingAnchor),
            page.trailingAnchor.constraint(equalTo: safe.trailingAnchor),
            page.bottomAnchor.constraint(equalTo: safe.bottomAnchor),
        ])
        page.show(row.text.text, internet: internet)
        screen.navigationItem.rightBarButtonItem = UIBarButtonItem(
            systemItem: .done,
            primaryAction: UIAction { [weak self] _ in self?.dismiss(animated: true) })
        let navigation = UINavigationController(rootViewController: screen)
        navigation.modalPresentationStyle = .fullScreen
        present(navigation, animated: true)
    }
}
