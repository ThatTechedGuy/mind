//! What: This file is responsible for the pictures of the notes in the memory, and for new pictures.
//! Why: a picture can have 20 MB, thus a scroll must not read and decode it again for each frame.
//! How: a cache keeps the decoded pictures, and iOS empties it when the memory is low. The core takes
//! PNG, JPEG, GIF, and WebP. A photo of an iPhone is HEIC, thus it becomes a JPEG first.

import ImageIO
import MindCore
import UIKit
import UniformTypeIdentifiers

final class Pictures {
    private let store: Store
    private let cache = NSCache<NSUUID, UIImage>()

    init(store: Store) {
        self.store = store
    }

    func cached(_ asset: UUID) -> UIImage? {
        cache.object(forKey: asset as NSUUID)
    }

    /// The picture `asset`, ready to draw.
    func load(_ asset: UUID) async throws -> UIImage? {
        if let picture = cached(asset) { return picture }
        let bytes = try await store.picture(asset: asset)
        let picture = await UIImage(data: bytes)?.byPreparingForDisplay()
        if let picture {
            cache.setObject(picture, forKey: asset as NSUUID)
        }
        return picture
    }

    func add(_ bytes: Data) async throws -> Picture {
        try await store.addPicture(bytes: Self.readable(bytes))
    }

    /// `bytes` in a format that the core takes. It gives other bytes back unchanged, and then the
    /// core refuses them with a reason.
    @concurrent nonisolated private static func readable(_ bytes: Data) async -> Data {
        let source = CGImageSourceCreateWithData(bytes as CFData, nil)
        let type = source.flatMap(CGImageSourceGetType).flatMap { UTType($0 as String) }
        let taken: [UTType] = [.png, .jpeg, .gif, .webP]
        guard let type, !taken.contains(type) else { return bytes }
        return UIImage(data: bytes)?.jpegData(compressionQuality: 0.9) ?? bytes
    }
}
