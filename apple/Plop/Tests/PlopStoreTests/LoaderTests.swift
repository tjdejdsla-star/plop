import AVFoundation
import Foundation
import PlopData
import Testing
import WebKit
@testable import PlopStore

@Suite struct LoaderTests {
    /// 지어낸 짧은 영상. 회색 네모가 1초 동안 밝아진다.
    private func film() async throws -> Data {
        let file = URL.temporaryDirectory.appending(path: "\(UUID().uuidString).mp4")
        defer { try? FileManager.default.removeItem(at: file) }
        let writer = try AVAssetWriter(outputURL: file, fileType: .mp4)
        let input = AVAssetWriterInput(
            mediaType: .video, outputSettings: [AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: 128, AVVideoHeightKey: 72])
        let pen = AVAssetWriterInputPixelBufferAdaptor(
            assetWriterInput: input, sourcePixelBufferAttributes: [kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA])
        writer.add(input)
        #expect(writer.startWriting())
        writer.startSession(atSourceTime: .zero)
        for i in 0..<10 {
            var made: CVPixelBuffer?
            CVPixelBufferCreate(nil, 128, 72, kCVPixelFormatType_32BGRA, nil, &made)
            let frame = try #require(made)
            CVPixelBufferLockBaseAddress(frame, [])
            memset(CVPixelBufferGetBaseAddress(frame), Int32(i * 20), CVPixelBufferGetDataSize(frame))
            CVPixelBufferUnlockBaseAddress(frame, [])
            while !input.isReadyForMoreMediaData { try await Task.sleep(for: .milliseconds(1)) }
            #expect(pen.append(frame, withPresentationTime: CMTime(value: CMTimeValue(i), timescale: 10)))
        }
        input.markAsFinished()
        await writer.finishWriting()
        return try Data(contentsOf: file)
    }

    @Test func our_own_address_leads_only_inside() throws {
        let media = try #require(Media("/found/abc%20d?small=1"))
        #expect(Loader.media(Loader.url(media)) == media)
        #expect(Loader.media(URL(string: "https://example.com/a")) == nil)
        #expect(Loader.media(nil) == nil)
    }

    @Test func the_same_picture_is_fetched_once() async throws {
        let (plop, fake) = try await joined([:], answers: ["/done/3/thumb": "그림"])
        let media = try #require(Media("/done/3/thumb"))
        async let one = plop.media.data(media)
        async let two = plop.media.data(media)
        #expect(try await one == two)
        _ = try await plop.media.data(media)
        #expect(fake.calls().filter { $0.path == "/done/3/thumb" }.count == 1)
    }

    @Test func a_film_opens_by_pieces() async throws {
        let (plop, fake) = try await joined([:])
        fake.serve("/found/film", try await film(), type: "video/mp4")
        let media = try #require(Media("/found/film"))
        let asset = try #require(plop.media.film(media))
        let (length, isPlayable) = try await asset.load(.duration, .isPlayable)
        #expect(isPlayable && abs(length.seconds - 1) < 0.2)
        let picture = try await AVAssetImageGenerator(asset: asset).image(at: CMTime(value: 5, timescale: 10)).image
        #expect(picture.width == 128 && picture.height == 72)
        #expect(fake.calls().contains { $0.path == "/found/film" && $0.headers["range"] != nil })
    }

    @Test func a_file_is_written_down_as_it_comes() async throws {
        let (plop, fake) = try await joined([:])
        let body = Data((0..<200_000).map { UInt8(truncatingIfNeeded: $0) })
        fake.serve("/found/sheet", body, type: "application/octet-stream")
        let media = try #require(Media("/found/sheet"))
        let file = try await plop.media.file(media, named: "표/하나.xlsx")
        defer { try? FileManager.default.removeItem(at: file.deletingLastPathComponent()) }
        #expect(file.lastPathComponent == "표-하나.xlsx")
        #expect(try Data(contentsOf: file) == body)
    }

    @Test func a_web_page_reads_its_parts_through_our_way() async throws {
        let (plop, fake) = try await joined([:])
        fake.serve("/found/page", Data("<html><script src='data.js'></script></html>".utf8), type: "text/html; charset=utf-8")
        fake.serve("/found/data.js", Data("document.title = '열렸어요'".utf8), type: "text/javascript")
        let set = WKWebViewConfiguration()
        set.setURLSchemeHandler(plop.media.gate(), forURLScheme: Loader.scheme)
        let view = WKWebView(frame: .init(x: 0, y: 0, width: 200, height: 200), configuration: set)
        let media = try #require(Media("/found/page"))
        view.load(URLRequest(url: try #require(Loader.url(media))))
        try await until("화면이 열린다", within: .seconds(20)) { view.title == "열렸어요" }
    }
}
