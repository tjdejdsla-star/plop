// 도구가 믿을 만한지 보는 함정들. 잘못된 단추를 일부러 섞어 두고, 도구가 하나도 놓치지 않고 엉뚱한 것을 탓하지도 않는지 본다.
// tools/press.sh trap 으로 돌린다. 배포하지 않는다.
import SwiftUI

/// 화면을 다시 열어도 남는 것. 가게에 낀 채 풀리지 않는 자료를 흉내 낸다.
@Observable final class TrapStore {
    var once = false
    var twice = 0
}

/// 앱의 `Again` 과 같은 손잡이. 화면만 처음으로 되돌린다.
struct TrapRoot: View {
    @State private var store = TrapStore()
    @State private var turn = 0

    var body: some View {
        TrapView(store: store).id(turn).onReceive(NotificationCenter.default.publisher(for: Notification.Name("press.again"))) { _ in turn += 1 }
    }
}

/// 함정마다 도구가 말해야 하는 것(tools/press/trap.py 가 견준다).
struct TrapView: View {
    let store: TrapStore
    @State private var count = 0
    @State private var menu = false
    @State private var asking = false
    @State private var on = false
    @State private var text = ""
    @State private var sent = ""
    @State private var said = ""
    @State private var tapped = 0
    @State private var slow = 0
    @State private var far = 0

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 10) {
                Text("함정").font(.title).accessibilityAddTraits(.isHeader)
                Text("셈 \(count)")
                good
                bad
                covers
                more
                Text("한참 아래").padding(.top, 700)
                Button("굴려야 보이는 단추") { far += 1 }
                Text("아래 \(far)")
                Button("굴려야 보이는 나쁜 단추") {}
            }
            .padding(20)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    @ViewBuilder private var good: some View {
        Button("하나 더하기") { count += 1 }
        Toggle("켜고 끄기", isOn: $on)
        HStack {
            TextField("할 말", text: $text).textFieldStyle(.roundedBorder).frame(width: 200).onSubmit { send() }
            Button("보내기") { send() }.disabled(text.isEmpty)
        }
        Text(sent.isEmpty ? "보낸 것 없음" : "보냄: \(sent)")
        Button("작은 메뉴") { menu.toggle() }
        if menu {
            VStack(alignment: .leading) {
                Button("메뉴의 좋은 줄") { said = "좋은 줄"; menu = false }
                Button("메뉴의 나쁜 줄") {}
                Button("메뉴의 지우기") { asking = true }
                if asking { Button("정말 지우기") { said = "지움"; asking = false; menu = false } }
            }
            .padding(.leading, 20)
        }
        Text("한 것 \(said)")
        Text("그냥 글을 누르면 셈").onTapGesture { tapped += 1 }.accessibilityAddTraits(.isButton)
        Text("글 \(tapped)")
    }

    @ViewBuilder private var bad: some View {
        Button("아무 일도 안 하는 단추") {}
        Button("한 번만 되는 단추") { if !store.once { store.once = true; count += 10 } }
        Button("세 번째에 안 되는 단추") { store.twice += 1; if store.twice % 4 != 2 { count += 100 } }
        Button("앱이 죽는 단추") { fatalError("일부러 죽었어요") }
        Button("오래 멈추는 단추") { Thread.sleep(forTimeInterval: 0.6); slow += 1 }
        Text("멈춤 \(slow)")
        Button {} label: { Color.gray.frame(width: 30, height: 20) }
        Button("꺼진 단추") {}.disabled(true)
    }

    @ViewBuilder private var covers: some View {
        ZStack {
            Button("보이지 않는 것에 덮인 단추") { count += 1000 }
            Color.black.opacity(0.001).frame(width: 260, height: 30).contentShape(Rectangle()).onTapGesture {}
        }
        ZStack(alignment: .leading) {
            Button("반만 덮인 단추             ") { count += 2000 }
            Color.black.opacity(0.001).frame(width: 60, height: 30).contentShape(Rectangle()).onTapGesture {}
        }
        Button { count += 5000 } label: {
            HStack { Text("빈 곳이 안 눌리는 줄"); Spacer(minLength: 200); Text("끝") }.frame(width: 420)
        }
        .buttonStyle(.plain)
        // 작은 그림의 둘레를 넓히는 두 가지. 모양만 넓힌 것이 실제로 눌리는지 본다
        HStack(spacing: 60) {
            Button { count += 3 } label: { Text("✕").frame(width: 20, height: 20).contentShape(Rectangle().inset(by: -12)) }
                .accessibilityLabel("둘레를 모양으로 넓힌 단추")
            Button { count += 4 } label: { Text("✕").frame(width: 20, height: 20).padding(12).contentShape(Rectangle()) }
                .padding(-12)
                .accessibilityLabel("둘레를 여백으로 넓힌 단추")
        }
        .buttonStyle(.plain)
        .padding(.vertical, 12)
    }

    @ViewBuilder private var more: some View {
        Text("오른쪽 단추 메뉴").contextMenu {
            Button("고정") { said = "고정" }
            Button("나쁜 메뉴 줄") {}
        }
        Text("두 번 누르면 셈").onTapGesture(count: 2) { tapped += 1 }
        // 아이폰의 하위 메뉴는 머리와 줄의 이름이 같을 수 있다
        Text("길게 누르면 하위 메뉴가 나오는 글").contextMenu {
            Menu("옮기기") {
                Button("옮기기") { said = "옮김" }
                Button("나쁜 곳") {}
            }
        }
        Button("글쇠로도 되는 단추") { count += 7 }.help("글쇠로도 되는 단추 ⌘K").keyboardShortcut("k")
    }

    private func send() {
        sent = text
        text = ""
    }
}
