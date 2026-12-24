import SwiftUI

/// 색. 밝음과 어두움이 한 값에 들어 있다.
/// 모두 무채색이고 색이 있는 것은 셋뿐이다: 내 차례의 개나리색, 스레드 이름의 파랑, AI 를 나타내는 점.
public nonisolated enum Tone {
    // 글은 또렷한 것부터 네 단계.

    /// 제목, 고른 것, 으뜸 단추.
    public static let strong = Color(Shade.strong)
    /// 읽는 글.
    public static let text = Color(Shade.text)
    /// 고르지 않은 메뉴와 그림 단추.
    public static let muted = Color(Shade.muted)
    /// 둘째 줄, 시각.
    public static let faint = Color(Shade.faint)
    /// 빈 칸의 자리 글과 글이 아닌 옅은 표시(꺾쇠, 기다림 점).
    public static let trace = Color(Shade.trace)
    /// 쓰는 칸의 자리 글. 시스템의 자리 글과 같은 진하기다.
    public static let hint = Color(Shade.hint)
    /// 짙은 판 위의 글과 켜진 스위치의 손잡이.
    public static let inverse = Color(Shade.gray(0xFF, 0x0B))

    // 판

    /// 읽는 화면의 바탕.
    public static let page = Color(Shade.gray(pick(0xFF, 0xF4), pick(0x1D, 0x00)))
    /// 카드를 늘어놓는 종이. Mac 의 첫 실행과 프로젝트 목록.
    public static let paper = Color(Shade.gray(pick(0xF5, 0xF4), pick(0x1C, 0x00)))
    /// Mac 창의 바닥. 칸 사이로 보인다.
    public static let desk = Color(Shade.gray(pick(0xF7, 0xF4), pick(0x10, 0x00)))
    /// 목록 칸.
    public static let side = Color(Shade.gray(pick(0xFB, 0xF4), pick(0x19, 0x00)))
    /// 카드와 입력칸.
    public static let card = Color(Shade.gray(0xFF, pick(0x24, 0x14)))
    /// 내 말풍선과 조용한 판.
    public static let fill = Color(Shade.gray(pick(0xF1, 0xEB), pick(0x2A, 0x1F)))
    /// 나란한 칸이 놓이는 낮은 자리, 막대의 빈 곳.
    public static let well = Color(Shade.gray(pick(0xEA, 0xEB), pick(0x2A, 0x1F)))
    /// 그 낮은 자리 위에서 고른 칸.
    public static let tile = Color(Shade.gray(pick(0xF5, 0xFF), pick(0x1C, 0x14)))
    /// 한 단계 짙은 판. 카드 안의 버금 단추, 꺼진 스위치.
    public static let deep = Color(Shade.gray(pick(0xDF, 0xE0), pick(0x33, 0x2A)))

    // 아래 바탕 위에 겹치는 옅은 막

    /// Mac 의 설정 상자를 두르고 줄을 나누는 선. 바탕이 한 가지라 겹치는 막이 아니다.
    public static let rule = Color(Shade.gray(0xE3, 0x2C, high: (0xB4, 0x5C)))
    /// 가는 선.
    public static let line = Color(pick(Shade.veil(0.085, 0.085), Shade.gray(0xE6, 0x22, high: (0xB4, 0x5C))))
    /// 칸과 입력칸의 테두리.
    public static let edge = Color(Shade.veil(0.15, pick(0.15, 0.17)))
    /// 손이 올라간 줄, 누르고 있는 줄.
    public static let hover = Color(Shade.veil(0.05, pick(0.05, 0.06)))
    /// 유리 위의 동그란 바탕. 작성칸의 더하기와 AI 점.
    public static let dip = Color(Shade.veil(0.07, 0.07))
    /// 고른 줄.
    public static let chosen = Color(Shade.chosen)
    /// 내 차례 점의 테두리. 밝은 바탕에서만 보인다.
    static let turnRim = Color(shade { isDark, _ in PlatformColor(red: 0.47, green: 0.33, blue: 0, alpha: isDark ? 0 : 0.28) })

    // 허락된 색

    /// 내 차례를 알리는 점.
    public static let turn = Color(Shade.color(0xF8C600, 0xFFD60A))
    /// 내 차례의 개수를 담은 판.
    public static let turnFill = Color(Shade.color(0xFFDA42, 0xFFD60A))
    /// 개나리색 위의 글.
    public static let turnInk = Color(Shade.color(0x1D1909, 0x1D1909))
    /// 묻지 않고 다 하는 가장 넓은 권한의 방패. 켜 둔 것을 잊지 않게 이것만 색이 있다.
    public static let free = Color.orange
    /// 되돌리기 어려운 것을 하는 글 단추(지우기, 연결 끊기).
    public static let danger = Color.red
    /// 프로젝트 방에서 스레드 이름.
    public static let thread = Color(Shade.color(0x2F6FDB, 0x8AB4F8))
}

/// 색의 원본. 글 상자와 움직이는 층은 이 값을 바로 쓴다.
nonisolated enum Shade {
    // 아이폰은 바탕이 순백과 순흑에 가까워 읽는 글도 가장 짙은 먹이다
    static let strong = gray(pick(0x1A, 0x0B), pick(0xEC, 0xF2), high: (0x00, 0xFF))
    static let text = gray(pick(0x3C, 0x0B), pick(0xC4, 0xF2), high: (pick(0x1A, 0x00), pick(0xEC, 0xFF)))
    static let muted = gray(pick(0x5F, 0x3A), pick(0xA0, 0xD0), high: (0x3C, 0xC4))
    static let faint = gray(pick(0x70, 0x64), pick(0x8A, 0xA6), high: (0x4A, 0xB4))
    static let trace = gray(pick(0x92, 0xA6), pick(0x72, 0x5C), high: (0x60, 0xA0))
    static let hint = shade { isDark, isHigh in
        pick(PlatformColor(white: isDark ? 1 : 0, alpha: isHigh ? 0.7 : isDark ? 0.55 : 0.5), PlatformColor(white: isDark ? 0.93 : 0.24, alpha: isHigh ? 0.6 : 0.3))
    }
    static let chosen = veil(0.085, pick(0.085, 0.11))
    static let selection = veil(0.16, 0.22)

    static func gray(_ light: Int, _ dark: Int, high: (light: Int, dark: Int)? = nil) -> PlatformColor {
        shade { isDark, isHigh in
            let value = isHigh ? (isDark ? high?.dark ?? dark : high?.light ?? light) : (isDark ? dark : light)
            return PlatformColor(white: CGFloat(value) / 255, alpha: 1)
        }
    }

    static func veil(_ light: CGFloat, _ dark: CGFloat) -> PlatformColor {
        shade { isDark, isHigh in
            let alpha = (isDark ? dark : light) * (isHigh ? 2 : 1)
            return PlatformColor(white: isDark ? 0.93 : 0.1, alpha: alpha)
        }
    }

    static func color(_ light: UInt32, _ dark: UInt32) -> PlatformColor {
        shade { isDark, _ in rgb(isDark ? dark : light) }
    }

    static func rgb(_ value: UInt32) -> PlatformColor {
        PlatformColor(
            red: CGFloat(value >> 16 & 0xFF) / 255,
            green: CGFloat(value >> 8 & 0xFF) / 255,
            blue: CGFloat(value & 0xFF) / 255,
            alpha: 1
        )
    }
}
