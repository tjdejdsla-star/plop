/// 몸짓이 나오는 때.
public nonisolated enum Situation: String, CaseIterable, Sendable { case working, idle, asking, hearing, sending, splitting, finishing, touching, trail, arriving }

/// 물방울이 할 줄 아는 몸짓.
public nonisolated enum Gesture: String, CaseIterable, Sendable {
    // 고민하는 고리와 일하는 꼬리물기
    case chase
    // 쉬는 중: 꾸벅, 혼자 잔물결, 부르르 털기, 골골, 잠꼬대
    case drowse, ripple, shake, purr, dream
    // 내 차례: 똑똑, 물결로 부르기
    case knock, beckon
    // 맡길 때: 곧장, 망설이다, 마중 나가서, 스르르, 휘어서, 쭈욱 빨아서, 꿀꺽하고 꾸벅, 맞닿았다가
    case sendStraight, sendShy, sendMeet, sendSoak, sendCurve, sendDraw, sendGulp, sendKiss
    // 나눌 때: 쑥, 디딤돌, 빗방울처럼, 내려가서 나뉘기, 하나씩 배웅
    case splitPlain, splitHop, splitTrickle, splitBelow, splitFarewell
    // 끝났을 때: 안기기, 안기고 꾸벅, 꼭 안아 주기, 콕 찍고 안기기, 말랑 박수
    case hug, hugNod, hugTight, hugPeck, hugClap
    // 처음 만질 때: 나란히 둘, 양옆으로 둘, 차례로 둘, 하나만
    case burstPair, burstWide, burstLate, burstOne
    // 갈라진 방울이 나와 있을 때 또 만지면: 물결, 간지럼, 말랑 튕기기, 퍼지는 떨림
    case touchRipple, touchTickle, touchBounce, touchSpread
    // 나타날 때: 맺혔다 차오르기, 똑 떨어져서, 처마 끝에서 똑
    case arriveSwell, arriveDrop, arriveEaves

    public var situation: Situation {
        switch self {
        case .chase: .working
        case .drowse, .ripple, .shake, .purr, .dream: .idle
        case .knock, .beckon: .asking
        case .sendStraight, .sendShy, .sendMeet, .sendSoak, .sendCurve, .sendDraw, .sendGulp, .sendKiss: .sending
        case .splitPlain, .splitHop, .splitTrickle, .splitBelow, .splitFarewell: .splitting
        case .hug, .hugNod, .hugTight, .hugPeck, .hugClap: .finishing
        case .burstPair, .burstWide, .burstLate, .burstOne, .touchRipple, .touchTickle, .touchBounce, .touchSpread: .touching
        case .arriveSwell, .arriveDrop, .arriveEaves: .arriving
        }
    }
    static func all(in situation: Situation) -> [Gesture] { allCases.filter { $0.situation == situation } }
}
