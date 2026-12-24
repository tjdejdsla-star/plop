import SwiftUI

/// 프로젝트의 그림. 이름에서 뜻이 보이는 것을 고른다.
/// `ProjectMark("가을 여행", 14)`
public struct ProjectMark: View {
    private let symbol: String
    private let size: CGFloat
    private let weight: Font.Weight
    @Environment(\.dynamicTypeSize) private var textSize

    public init(_ name: String, _ size: CGFloat = Glyph.usual, _ weight: Font.Weight = .regular) {
        symbol = ProjectSymbol.of(name)
        self.size = size
        self.weight = weight
    }

    public var body: some View {
        Image(systemName: symbol)
            .symbolRenderingMode(.monochrome)
            .font(.system(size: size * TypeStep.head.factor(textSize), weight: weight))
            .accessibilityHidden(true)
    }
}

nonisolated enum ProjectSymbol {
    /// 위에 있는 것이 이긴다. 뜻이 좁은 낱말을 넓은 낱말보다 앞에 둔다.
    private static let meanings: [(symbol: String, words: [String])] = [
        ("drop", ["plop", "플롭"]),
        ("pencil.line", ["기록", "글쓰기", "원고", "일기"]),
        ("checklist", ["평가", "채점", "점검", "할 일"]),
        ("cpu", ["자동", "에이전트", "로봇", "agent", "bot"]),
        ("camera.macro", ["식물", "텃밭", "화분", "정원", "꽃"]),
        ("paintbrush.pointed", ["그림", "디자인", "시안", "일러스트", "화보", "design"]),
        ("graduationcap", ["학교", "수업", "학생", "교실", "학급", "강의"]),
        ("hammer", ["작업", "공방", "도구", "수리"]),
        ("book.closed", ["책", "독서", "공부", "시험"]),
        ("textformat", ["글꼴", "글씨", "폰트", "font"]),
        ("camera", ["사진", "카메라", "photo"]),
        ("play.rectangle", ["영상", "비디오", "광고", "유튜브", "video"]),
        ("server.rack", ["서버", "배포", "운영", "server"]),
        ("app", ["아이폰", "노트", "앱", "맥", "app"]),
        ("wonsign", ["가계", "예산", "세금", "통장", "돈"]),
        ("airplane", ["여행", "비행", "여정", "trip", "travel"]),
        ("music.note", ["음악", "노래", "소리", "music"]),
        ("figure.run", ["운동", "달리기", "건강"]),
        ("envelope", ["메일", "편지", "알림", "소식"]),
        ("house", ["집", "살림", "가족", "이사", "home"]),
        ("calendar", ["일정", "달력", "시간표"]),
        ("magnifyingglass", ["연구", "조사", "분석", "보고"]),
        ("bag", ["쇼핑", "구매", "주문", "shop"]),
    ]
    private static let others = ["square.stack.3d.up", "circle.hexagongrid", "cube", "seal", "shippingbox", "diamond", "triangle", "capsule"]

    static func of(_ name: String) -> String {
        let name = name.lowercased()
        if let found = meanings.first(where: { $0.words.contains(where: name.contains) }) { return found.symbol }
        // 뜻을 모르는 이름도 볼 때마다 같은 그림이어야 한다. 시스템의 해시는 켤 때마다 달라 쓰지 않는다
        let sum = name.unicodeScalars.reduce(0) { ($0 * 31 + Int($1.value)) & 0xFFFF }
        return others[sum % others.count]
    }
}
