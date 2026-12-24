import Photos
import PlopData
import PlopScreens

/// 사진 보관함: 찾기, 앨범에 모으기, 지우기.
enum Pictures {
    static func find(_ wish: Wish) async throws -> Hand.Done {
        try await allow()
        let photos = await look(wish)
        return .init(photos.isEmpty ? say("그런 사진이 없어요") : say("사진 \(photos.count)장을 찾아 plop 에 알려 줬어요"), ["photos": .array(photos)])
    }

    @concurrent private static func look(_ wish: Wish) async -> [JSON] {
        let options = PHFetchOptions()
        options.predicate = NSCompoundPredicate(andPredicateWithSubpredicates: tests(wish))
        options.sortDescriptors = [NSSortDescriptor(key: "creationDate", ascending: false)]
        options.fetchLimit = min(50, max(1, wish.args["limit"].int ?? 20))
        var photos: [JSON] = []
        PHAsset.fetchAssets(with: options).enumerateObjects { photo, _, _ in
            let kind = photo.mediaType == .video ? "video" : photo.mediaSubtypes.contains(.photoScreenshot) ? "screenshot" : "photo"
            photos.append([
                "id": .string(photo.localIdentifier), "date": photo.creationDate?.stamp ?? .string(""), "kind": .string(kind),
                "w": .int(photo.pixelWidth), "h": .int(photo.pixelHeight),
            ])
        }
        return photos
    }

    private nonisolated static func tests(_ wish: Wish) -> [NSPredicate] {
        let calendar = Calendar.current
        var tests: [NSPredicate] = []
        if let from = wish.date("from") { tests.append(NSPredicate(format: "creationDate >= %@", calendar.startOfDay(for: from) as NSDate)) }
        if let to = wish.date("to"), let end = calendar.date(byAdding: .day, value: 1, to: calendar.startOfDay(for: to)) {
            tests.append(NSPredicate(format: "creationDate < %@", end as NSDate))
        }
        switch wish["kind"] {
        case nil: break
        case "video": tests.append(NSPredicate(format: "mediaType == %d", PHAssetMediaType.video.rawValue))
        case "screenshot": tests.append(NSPredicate(format: "(mediaSubtypes & %d) != 0", PHAssetMediaSubtype.photoScreenshot.rawValue))
        default: tests.append(NSPredicate(format: "mediaType == %d", PHAssetMediaType.image.rawValue))
        }
        return tests
    }

    static func gather(_ wish: Wish) async throws -> Hand.Done {
        let ids = wish.list("ids")
        guard let name = wish["name"] else { throw Hand.Cannot(say("앨범 이름이 없어요")) }
        guard !ids.isEmpty else { throw Hand.Cannot(say("옮길 사진이 없어요")) }
        try await allow()
        do {
            try await PHPhotoLibrary.shared().performChanges { @Sendable in
                let photos = PHAsset.fetchAssets(withLocalIdentifiers: ids, options: nil)
                let same = PHFetchOptions()
                same.predicate = NSPredicate(format: "title == %@", name)
                let old = PHAssetCollection.fetchAssetCollections(with: .album, subtype: .albumRegular, options: same).firstObject
                let album = old.flatMap { PHAssetCollectionChangeRequest(for: $0) } ?? .creationRequestForAssetCollection(withTitle: name)
                album.addAssets(photos)
            }
        } catch { throw Hand.Cannot(say("앨범에 넣지 못했어요")) }
        let count = PHAsset.fetchAssets(withLocalIdentifiers: ids, options: nil).count
        return .init(say("사진 \(count)장을 ‘\(name)’ 앨범에 넣었어요"), ["album": .string(name), "added": .int(count)])
    }

    /// iOS 가 한 번 더 묻는다. 지운 것은 "최근 삭제된 항목"에 30일 남는다.
    static func delete(_ wish: Wish) async throws -> Hand.Done {
        let ids = wish.list("ids")
        guard !ids.isEmpty else { throw Hand.Cannot(say("지울 사진이 없어요")) }
        try await allow()
        let count = PHAsset.fetchAssets(withLocalIdentifiers: ids, options: nil).count
        guard count > 0 else { throw Hand.Cannot(say("그 사진이 이제 없어요")) }
        do {
            try await PHPhotoLibrary.shared().performChanges { @Sendable in PHAssetChangeRequest.deleteAssets(PHAsset.fetchAssets(withLocalIdentifiers: ids, options: nil)) }
        } catch { throw Hand.Cannot(say("사진을 지우지 않았어요")) }
        return .init(say("사진 \(count)장을 지웠어요. 사진 앱 최근 삭제된 항목에 30일 남아요"), ["deleted": .int(count)])
    }

    private static func allow() async throws {
        let status = await PHPhotoLibrary.requestAuthorization(for: .readWrite)
        guard status == .authorized || status == .limited else { throw Hand.Cannot.denied(say("사진")) }
    }
}
