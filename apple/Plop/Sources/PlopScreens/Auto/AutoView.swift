import SwiftUI

/// 정한 때에, 또는 신호가 오면 저절로 하는 일.
public struct AutoView: View {
    private let part: Place.Auto

    public init(_ part: Place.Auto) {
        self.part = part
    }

    public var body: some View { Later("자동화") }
}

/// 예약 하나를 보고 고치는 자리.
public struct BookingView: View {
    private let id: Int?

    public init(_ id: Int?) {
        self.id = id
    }

    public var body: some View { Later("예약") }
}

/// 만들고 있는 기능의 계획.
public struct PlanView: View {
    private let id: String

    public init(_ id: String) {
        self.id = id
    }

    public var body: some View { Later("기능 만들기") }
}
