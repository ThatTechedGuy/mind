//! What: This file is responsible for the pictures of the notes in the memory, and for new pictures.
//! Why: a picture can have 20 MB, thus a scroll must not read and decode it again for each frame.
//! How: a cache keeps the decoded pictures, and iOS empties it when the memory is low. A photo can have
//! 48 million pixels, thus the app decodes only as many as the screen shows. The core takes PNG, JPEG,
//! GIF, and WebP, and reads the size without the turn that a camera saves in the file. Thus a HEIC and a
//! turned photo become an upright JPEG first.

import ImageIO
import MindCore
import UIKit
import UniformTypeIdentifiers

final class Pictures {
    private let store: Store
    private let cache = NSCache<NSUUID, UIImage>()

    init(store: Store) {
        self.store = store
        cache.totalCostLimit = 200 << 20
    }

    func cached(_ asset: UUID) -> UIImage? {
        cache.object(forKey: asset as NSUUID)
    }

    /// The picture `asset`, ready to draw.
    func load(_ asset: UUID) async throws -> UIImage? {
        if let picture = cached(asset) { return picture }
        let bytes = try await store.picture(asset: asset)
        guard let picture = await Self.decode(bytes) else { return nil }
        let image = UIImage(cgImage: picture)
        cache.setObject(image, forKey: asset as NSUUID, cost: picture.bytesPerRow * picture.height)
        return image
    }

    func add(_ bytes: Data) async throws -> Picture {
        try await store.addPicture(bytes: Self.readable(bytes))
    }

    /// The picture on the clipboard, or `nil`.
    static var copied: Data? {
        let types: [UTType] = [.png, .jpeg, .heic, .heif, .gif, .webP, .tiff]
        let clipboard = UIPasteboard.general
        return types.lazy.compactMap { clipboard.data(forPasteboardType: $0.identifier) }.first
    }

    /// The bytes of a file that the user picked.
    @concurrent nonisolated static func read(_ file: URL) async throws -> Data {
        let allowed = file.startAccessingSecurityScopedResource()
        defer { if allowed { file.stopAccessingSecurityScopedResource() } }
        return try Data(contentsOf: file)
    }

    /// The picture in `bytes`, with only the pixels that a screen can show.
    @concurrent nonisolated private static func decode(_ bytes: Data) async -> CGImage? {
        guard let source = CGImageSourceCreateWithData(bytes as CFData, nil) else { return nil }
        let size = size(of: source)
        // The widest iPhone has less than 3,000 pixels in landscape. A very long picture must also
        // stay under the limit of the GPU.
        let shrink = min(1, 3000 / size.width, 8192 / size.height)
        return picture(in: source, side: max(size.width, size.height) * shrink, upright: false)
    }

    /// `bytes` in a format that the core takes. It gives other bytes back unchanged, and then the
    /// core refuses them with a reason.
    @concurrent nonisolated private static func readable(_ bytes: Data) async -> Data {
        guard let source = CGImageSourceCreateWithData(bytes as CFData, nil) else { return bytes }
        let type = CGImageSourceGetType(source).flatMap { UTType($0 as String) }
        let taken: [UTType?] = [.png, .jpeg, .gif, .webP]
        let turn = properties(of: source)[kCGImagePropertyOrientation] as? Int ?? 1
        if taken.contains(type), turn == 1 { return bytes }
        let size = size(of: source)
        let upright = picture(in: source, side: max(size.width, size.height), upright: true)
        guard let image = upright.map({ UIImage(cgImage: $0) }) else { return bytes }
        // The core takes at most 20 MB, and a JPEG is larger than its HEIC.
        let jpegs = [0.9, 0.7, 0.5].lazy.compactMap { image.jpegData(compressionQuality: $0) }
        return jpegs.first { $0.count <= 20 << 20 } ?? bytes
    }

    nonisolated private static func properties(of source: CGImageSource) -> [CFString: Any] {
        CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any] ?? [:]
    }

    nonisolated private static func size(of source: CGImageSource) -> CGSize {
        let properties = properties(of: source)
        return CGSize(
            width: properties[kCGImagePropertyPixelWidth] as? CGFloat ?? 1,
            height: properties[kCGImagePropertyPixelHeight] as? CGFloat ?? 1)
    }

    /// The first picture in `source`, with its long side at most `side` pixels long.
    nonisolated private static func picture(
        in source: CGImageSource, side: CGFloat, upright: Bool
    ) -> CGImage? {
        CGImageSourceCreateThumbnailAtIndex(
            source, 0,
            [
                kCGImageSourceCreateThumbnailFromImageAlways: true,
                kCGImageSourceCreateThumbnailWithTransform: upright,
                kCGImageSourceShouldCacheImmediately: true,
                kCGImageSourceThumbnailMaxPixelSize: side,
            ] as CFDictionary)
    }
}
