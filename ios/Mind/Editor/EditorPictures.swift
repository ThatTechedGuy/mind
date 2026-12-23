//! What: This file is responsible for a new picture in a note, and for the full view of an artifact.
//! Why: a picture comes from the photos, from the files, or from the clipboard, and all three must
//! save it in the same way.
//! How: the pickers of iOS give only the picture that the user picked, thus Mind needs no access to
//! the photos. A paste comes from the menu of the text, which iOS trusts: a button of the app would ask
//! for a permission each time. The core saves the bytes first. Then the block gets the picture. A failure shows an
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
        sheet.addAction(UIAlertAction(title: "Cancel", style: .cancel))
        sheet.popoverPresentationController?.sourceView = view
        present(sheet, animated: true)
    }

    func pastePicture(in block: UUID) {
        guard let bytes = Pictures.copied else { return }
        add(to: block) { bytes }
    }

    func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
        picker.dismiss(animated: true)
        guard let provider = results.first?.itemProvider, let block = pictureTarget else { return }
        _ = provider.loadDataRepresentation(for: .image) { [weak self] bytes, error in
            Task { @MainActor in
                self?.add(to: block) {
                    if let bytes { return bytes }
                    throw error ?? CocoaError(.fileReadUnknown)
                }
            }
        }
    }

    func documentPicker(_ picker: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        guard let url = urls.first, let block = pictureTarget else { return }
        add(to: block) { try await Pictures.read(url) }
    }

    /// Saves the picture that `bytes` gives, and shows it in the block `block`.
    private func add(to block: UUID, _ bytes: @escaping () async throws -> Data) {
        app.run("Mind could not add the picture") { [self] in
            let picture = try await pictures.add(try await bytes())
            act { $0.placePicture(block: block, picture: picture) }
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
