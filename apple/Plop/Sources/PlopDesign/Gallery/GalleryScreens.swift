#if DEBUG
import SwiftUI

struct InputsPage: View {
    @State private var name = ""
    @State private var word = "전시"
    @State private var key = "abcdefgh"
    @State private var bad = "홍보 자료/초안"
    @State private var short = ""
    @State private var long = Words.paragraph + "\n\n" + Words.paragraph
    @State private var typing = true

    var body: some View {
        Sheet {
            Sample("한 줄") {
                Field($name, "이름")
                Field($word, "찾기", .search)
                Field($key, "열쇠", secret: true)
                Field($bad, "폴더 이름", problem: "이름에 빗금은 쓸 수 없어요")
            }
            Sample("여러 줄") {
                box { Editor($short, "메시지 입력", focus: $typing) {} }
                box { Editor($long, "메시지 입력", lines: 1...5) {} }
            }
            Sample("초점") {
                Text("글쇠로 고른 자리").type(.row).padding(.horizontal, 16).frame(height: 40)
                    .background(Tone.fill, in: Capsule()).focusRing(true, Capsule())
            }
        }
    }

    private func box(@ViewBuilder _ content: () -> some View) -> some View {
        content().padding(14).background(Tone.card, in: .bubble).overlay { Bubble().strokeBorder(Tone.edge) }
    }
}

struct MenuPage: View {
    @State private var open = true
    @State private var toasts = Toasts()

    var body: some View {
        VStack {
            HStack {
                Text("작은 전시회").type(.title).foregroundStyle(Tone.strong)
                Spacer()
                GlassButton(.dots, "더 보기") { open.toggle() }
                    .popup($open) {
                        MenuList([
                            MenuItem("고정", .pin, keys: "⌘P") {},
                            MenuItem("이름 바꾸기", .rename) {},
                            MenuItem("알림 조용히", .mute, chosen: true) {},
                        ], [
                            MenuItem("보관", .archive, keys: "⌘E") {},
                            MenuItem("모두 지우기", .trash, again: "되돌릴 수 없어요") {},
                        ])
                    }
            }
            .padding(Space.side)
            Spacer()
        }
        .toasts(toasts)
        .onAppear { toasts.show("스레드를 보관했어요") { open = true } }
    }
}

struct WaitingPage: View {
    var body: some View {
        Sheet {
            Sample("불러오는 중") { SkeletonRows(4) }
            Sample("그림") {
                HStack(spacing: 10) {
                    Photo("sample", width: 150, height: 104)
                    Photo("missing", width: 150, height: 104)
                }
                .environment(\.photos, Photos { name in name == "sample" ? await PhotoSample.bytes() : nil })
            }
            Card { Blank("아직 메모가 없어요", .memo, sub: "링크나 생각을 담아 두면 여기에 모여요") { GlassButton("메모 쓰기", .plus) {} } }
        }
    }
}

struct TalkPage: View {
    @State private var text = ""
    @State private var typing = false
    @State private var place = ScrollPosition(edge: .top)
    @State private var toasts = Toasts()

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                Text("입구에 걸 소개 글을 써 줘").type(.body).foregroundStyle(Tone.strong)
                    .padding(.horizontal, 18).padding(.vertical, 12)
                    .background(Tone.fill, in: .bubble)
                    .frame(maxWidth: .infinity, alignment: .trailing)
                Text(Words.paragraph).type(.body).foregroundStyle(Tone.text)
                work
                question
                result
                ThinkingDots()
            }
            .frame(maxWidth: Extent.home)
            .padding(.horizontal, Space.side)
            .padding(.vertical, Space.large)
            .frame(maxWidth: .infinity)
        }
        .toBottom($place)
        .toasts(toasts)
        .topBar {
            HeadBar("소개문 쓰기", kicker: "작은 전시회", back: isMac ? nil : {}) {
                GlassButton(.search, "찾기", keys: "⌘F") {}
                GlassButton(.dots, "더 보기") {}
            }
        }
        .bottomBar { composer }
    }

    private var work: some View {
        Card {
            VStack(alignment: .leading, spacing: 12) {
                HStack(spacing: 8) {
                    Mark.running
                    Text("작품 배치도 그리기").type(.row, .semibold).foregroundStyle(Tone.strong)
                    Spacer()
                    EngineDot(.claude)
                }
                Text("안쪽 벽의 너비를 재는 중").type(.sub).foregroundStyle(Tone.faint)
                Steps(done: 2, of: 4, running: true)
            }
        }
    }

    private var question: some View {
        Card {
            VStack(alignment: .leading, spacing: 14) {
                Text("소개문을 어느 쪽으로 할까요").type(.row, .semibold).foregroundStyle(Tone.strong)
                Text("짧은 글은 다섯 줄, 긴 글은 한 쪽이에요").type(.sub).foregroundStyle(Tone.faint)
                GlassRow {
                    GlassButton("긴 글", wide: true) {}
                    GlassButton("짧은 글", nil, .main, wide: true) {}
                }
            }
        }
    }

    private var result: some View {
        Rows(icons: true) {
            Row("소개문 초안", .text, sub: "다섯 줄, 입구 벽에 맞춘 크기", action: {}) { EngineDot(.gemini) }
            Row("다음 할 일 정하기", .steps, opens: true, action: {})
        }
    }

    private var composer: some View {
        GlassPanel(radius: pick(21, 25)) {
            HStack(alignment: .bottom, spacing: pick(8, 5)) {
                GlassButton(.plus, "더하기") { toasts.show("파일을 지웠어요") {} }
                Editor($text, "메시지 입력", focus: $typing) { text = "" }.padding(.vertical, pick(5, 11))
                GlassButton(text.isEmpty ? .mic : .send, text.isEmpty ? "받아쓰기" : "보내기", .main) { text = "" }
            }
            .padding(pick(5, 3))
        }
        .frame(maxWidth: 808)
        .padding(.horizontal, 12)
        .padding(.bottom, pick(12, 4))
    }
}

struct LongPage: View {
    @State private var on = true
    @State private var part = 0

    var body: some View {
        Sheet {
            Rows(icons: true) {
                Row(Words.longKorean, .project, sub: Words.longEnglish, note: "오후 11:48", opens: true, action: {})
                Row(Words.longEnglish, .memo, sub: Words.longKorean, action: {}) { Badge(12, turn: true) }
                SwitchRow(Words.longKorean, $on, .bell, sub: Words.longEnglish)
            }
            Rows { Confirm("이 스레드와 만든 파일을 모두 지우면 다시 가져올 수 없어요", yes: "모두 지우기", accept: {}, no: {}).padding(.horizontal, 16) }
            GlassRow {
                GlassButton("고칠 곳을 자세히 적어 보내기", wide: true) {}
                GlassButton("Accept and continue", nil, .main, wide: true) {}
            }
            Chooser($part, [
                Choice(0, "전시 준비"), Choice(1, "Correspondence", count: 24), Choice(2, "인쇄와 배송"), Choice(3, "Accounting"), Choice(4, "그 밖의 것"),
            ])
            SectionHead(Words.longEnglish, count: 128)
            Hint(Words.longKorean, .help)
            Card { Text(Words.paragraph).type(.body) }
        }
        .topBar { HeadBar(Words.longKorean, kicker: Words.longEnglish, back: {}) { GlassButton(.dots, "더 보기") {} } }
    }
}

/// 사진 자리를 살피려고 그려 낸 그림. 실제 사진처럼 크다.
private enum PhotoSample {
    @concurrent static func bytes() async -> Data? {
        let width = 3000, height = 2000
        guard let paper = CGContext(
            data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue
        ) else { return nil }
        paper.setFillColor(gray: 0.82, alpha: 1)
        paper.fill(CGRect(x: 0, y: 0, width: width, height: height))
        for step in 0..<40 {
            paper.setFillColor(gray: 0.35 + CGFloat(step) / 70, alpha: 1)
            paper.fillEllipse(in: CGRect(x: 40 * step, y: 25 * step, width: width - 60 * step, height: height - 40 * step))
        }
        guard let image = paper.makeImage() else { return nil }
        let data = NSMutableData()
        guard let out = CGImageDestinationCreateWithData(data, "public.jpeg" as CFString, 1, nil) else { return nil }
        CGImageDestinationAddImage(out, image, nil)
        return CGImageDestinationFinalize(out) ? data as Data : nil
    }
}
#endif
