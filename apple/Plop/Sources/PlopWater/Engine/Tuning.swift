/// 물의 성질. 오래 보고 맞춘 값이라 한 자리도 바꾸지 않는다. 바꾸면 움직임이 달라지고 TraceTests 가 알아챈다.
/// 길이는 큰 물방울의 쉬는 반지름이 62 일 때, 시간은 초.
nonisolated enum Tuning {
    /// 한 걸음. 가장 빠른 떨림(작은 방울)도 튀지 않는 길이.
    static let dt = 1.0 / 240
    /// 다른 값들이 맞춰진 바탕 반지름.
    static let size = 62.0

    enum Breath {
        static let rate = 1.25, sway = 0.2                  // 숨의 빠르기와 들쭉날쭉함
        static let swell = 0.012, rise = 1.4, long = 0.018  // 한 번 숨쉴 때 부풀고 떠오르고 길어지는 만큼
        static let stir = 0.012, lean = 0.007               // 가만있어도 겉면이 살아 있게
        static let gloss = Point(0.05, 0.03)
        static let pace = 0.09                              // 같은 몸짓도 할 때마다 빠르기가 조금 다르게
        static let voice = 0.07                             // 말하는 소리가 클수록 부푼다
    }

    enum Force {
        static let push = 0.034, kick = 0.028               // 힘이 한순간에 튀지 않고 스며드는 시간
        static let fade = 2.2                               // 받은 충격을 잊는 빠르기
    }

    enum Body {
        static let pull = 70.0, drag = 11.5                 // 제자리로 느긋하게
        static let heldPull = 300.0, heldDrag = 25.0        // 손에 끌릴 때는 손끝에 붙는다
        static let growPull = 135.0, growDrag = 16.0        // 크기는 살짝 지나쳤다 앉는다
        static let give = 22.0, refill = 10.0               // 물을 내주기는 빨리, 되차오르기는 천천히
        static let awayFrom = 0.05, awayOver = 0.55         // 나간 방울을 "떠났다"고 치는 거리(반지름 기준)
        static let still = 4.0                              // 이보다 느리면 길어지지 않는다
        static let runStretch = 1.0 / 3000, runMost = 0.08  // 달리면 달리는 쪽으로 길어진다
        static let lureTip = 0.028, lureStretch = 0.060     // 당기는 방울 쪽으로 겉면이 마중 나간다
        static let least = 0.004                            // 이보다 작은 쏠림은 없는 것으로 친다
        static let gloss = 14.0                             // 빛이 뒤따르는 빠르기
    }

    /// 속에서 한 박자 늦게 쏠리는 물.
    enum Slosh {
        static let shove = 0.030, pull = 150.0, drag = 5.4
        static let most = 0.55, tip = 0.10, gloss = 0.55
    }

    enum Shape {
        static let give = 1.6                               // 늘어남이 타원체로 드러나는 정도
        static let longRate = 15.5, heavyRate = 30.0        // 두 결이 떠는 빠르기
        static let longDrag = 0.225, heavyDrag = 0.30       // 잔떨림은 오래
        static let longThick = 0.55, heavyThick = 0.5       // 큰 출렁임은 금세 죽는다
        static let slack = 0.40, slackAt = 0.28, heavySlack = 1.8  // 크게 늘어나면 되돌리는 힘이 물러진다
        static let quickMost = 2.4, quickPower = 1.5, quickFrom = 14.0  // 작은 물방울일수록 빨리 떤다
        static let relax = 0.20, relaxed = 0.92             // 바라는 모양이 이어지면 풀려 동그래진다
        static let wishLong = (0.12, 0.19), wishHeavy = (0.020, 0.042)  // 버티기 시작하는 만큼과 끝
        static let long = (0.15, 0.21), heavy = (0.035, 0.06)
    }

    enum Drop {
        static let most = 17                                // 한 번에 나와 있을 수 있는 방울
        static let depth = 440.0                            // 앞으로 올수록 크게 보이는 정도
        static let runStretch = 1.0 / 1700, runMost = 0.30
        static let tugStretch = 0.20
        static let rate = 15.5, ratePower = 0.9, rateMost = 60.0, rateFrom = 8.0
        static let ring = 0.2                               // 날아갈 때의 떨림은 오래 간다
        static let wish = (0.17, 0.28), shape = (0.24, 0.33)
        static let bump = 2.1, bumpLeast = 0.12             // 들어온 물의 양이 충격이 되는 정도
        static let guestSwell = 30.0                        // 밖에서 온 물이 들어오면 부푼다
    }

    /// 돌아오는 길. 천천히 떠나 빨라졌다가 가까울수록 느긋해지고, 도중에 멈추지 않는다.
    enum Return {
        static let zone = 0.62, zoneSize = 17.0, zoneLeast = 0.66   // 서로 당기기 시작하는 틈
        static let near = 2.9, far = 3.1, most = 470.0              // 다가오는 빠르기
        static let hurried = 1.35                                   // 또 눌렀을 때, 다음 몸짓이 기다릴 때
        static let queue = 0.34                                     // 여럿이면 뒤엣것을 늦춰 하나씩 닿게
        static let start = 0.30, gain = 9.0, brake = 13.0
        static let straighten = 3.0, straightenNear = 5.0, straightenAt = 1.6  // 옆으로 흐르던 빠르기가 잦아든다
        static let depthPull = 90.0, depthDrag = 17.0
    }

    /// 닿은 방울이 한 덩어리로 들어오는 길. 거의 닿아서야 이어지고, 이어지면 묽게 빨려 든다.
    enum Sip {
        static let least = 2.5, roomy = 1.15, deep = 0.8    // 이어질 수 있는 크기와 자리
        static let slow = 2.4, quick = 3.0                  // 바탕 빠르기의 폭(반지름 기준)
        static let linkShare = 0.62, linkSize = 0.04, link = 0.8     // 두 겉면이 이어지는 틈
        static let greetSize = 0.26, greet = 1.5            // 겉면이 마중 나가기 시작하는 틈
        static let spin = 6.0, spinFade = 7.0
        static let draw = 0.10, gulp = 0.02                 // 끌려오며 조금 빨라진다
        static let rest = 0.55, restFrom = 0.55, restOver = 0.45     // 느긋해지는 것은 겉에서 안 보이게 다 들어간 뒤
        static let gain = 9.0, brake = 12.0, brakeMost = 2.5
        static let depth = 1.9                              // 이만큼(제 반지름 기준) 들어가면 끝
        static let melt = 0.80, meltFrom = 0.30             // 들어가며 녹는 양
        static let swell = 0.050, swellUntil = 0.92
        static let bumpAt = 0.16, bump = 0.42
        static let longest = 2.5
        static let stretch = 0.13, flatten = 0.24, flattenFrom = 0.18, flattenOver = 0.5  // 다가올 때 길어지고, 스미며 퍼진다
        static let rate = 0.8, ring = 0.75
        static let depthFollow = 14.0
    }

    /// 두 겉면을 잇는 목.
    enum Neck {
        static let size = 0.55, least = 1.2, most = 15.0    // 붙어 있을 때 잇는 폭
        static let longest = 0.62, longestPlus = 4.0        // 끊기기까지 늘어날 수 있는 틈
        static let last = 0.17, lastSize = 0.0045           // 가늘어진 채 버티는 시간
        static let leavingPull = 1150.0, comingPull = 760.0 // 이어진 동안 서로 당긴다
        static let callAt = 0.42, call = 0.75               // 닿기 직전의 끌림
        static let bodyShare = 2.4
        static let greet = 1.2                              // 닿는 순간의 되튐
        static let snap = 3.4, snapBody = 3.2, snapTip = 1.8, snapPush = 60.0, snapOther = 1.6
        static let snapRipple = (at: 0.75, depth: 5.0, width: 0.16)
        static let thin = 0.9, thread = 0.6                 // 끊기기 직전의 실
        static let widest = 44.0
        static let settle = 12.0, thinning = 45.0, apart = 26.0      // 폭이 따라가는 빠르기
        static let pinned = 1.1, pinnedPull = 300.0         // 바닥에 붙은 방울의 목은 길게 끌리지 않고 바로 떨어진다
        static let pinnedSize = 1.9, pinnedFollow = 170.0
        static let skin = 0.7, skinFollow = 60.0, skinTouch = 2.5, skinLeave = 8.0  // 살갗만 닿고 섞이지 않을 때
    }

    /// 작은 방울이 들어온 충격.
    enum Bump {
        static let crowd = 1.6                              // 잇달아 들어오면 뒤엣것은 살살
        static let squash = 4.7, tip = 1.5, push = 74.0
        static let ripple = (at: 0.70, depth: 6.6, most: 8.5, width: 0.235)
    }

    enum Ripple {
        static let speed = 3.1, drag = 2.9, thick = 0.022, keep = 0.9994
        static let narrowest = 0.15                         // 이보다 가는 물결은 떨려 보인다
        static let depth = 0.80, crowd = 1.3                // 이미 일렁이면 덜 얹는다
        static let still = 1e-5
    }

    enum Hand {
        static let pull = 420.0, drag = 38.0                // 끄는 동안
        static let freePull = 66.0, freeDrag = 10.8         // 놓으면 출렁이며 돌아온다
        static let lure = 0.55
        static let dentPull = 420.0, dentDrag = 34.0, undentDrag = 26.0
        static let spread = 3.2, spreadSize = 0.022, spreadSink = 0.03, spreadFlat = 0.075  // 오래 누를수록 납작
        static let cling = 0.11, clingDepth = 16.0          // 떼면 손끝에 잠깐 붙었다 떨어진다
        static let letGo = 1.4
    }

    /// 끌고 간 자리에 남는 물. 지나간 너비 안에 크고 작은 방울이 흩어져 남는다. 한 번에 많아야 넷.
    enum Trail {
        static let most = 4
        static let bigOdds = 0.38, big = (8.4, 12.4), small = (2.8, 4.2)  // 남는 방울의 반지름. 큰 것은 가끔, 나머지는 작다
        static let aside = 0.36                             // 가운데에서 비켜나는 만큼(반지름 기준)
        static let need = 0.22, needMore = 0.92, needOdds = 0.95, needMost = 2.6, first = 0.8  // 다음 자리까지의 길. 짧은 것이 잦고 가끔 아주 길다
        static let from = 0.7, over = 2.2, least = 1.4      // 이보다 천천히 끌면 물이 뒤처지지 않는다
        static let skim = 16.0, taken = 0.2                 // 빨리 지날수록 사이가 멀어진다. 자리가 차 있으면 이만큼 더 간다
        static let inset = 1.5, filled = 0.5                // 몸 밑에서 드러난다. 그때 이미 찬 물
        static let keep = 0.10, flow = 30.0, drag = 24.0, jolt = 1.1
        static let room = 3.0                               // 남은 방울 위에는 겹쳐 남지 않는다
        static let settled = 0.10, rest = 0.14, stay = (0.9, 1.7)  // 떨어진 뒤 머무는 시간. 계속 끌고 다니면 stay 만큼
        static let slow = 1.3, slowFor = 0.05               // 몸이 느려졌다고 보는 빠르기와 시간
        static let call = 0.07, reach = 26.0, uneven = (0.75, 1.25), apart = 0.16  // 당기는 힘은 가까운 데부터 먼 데로 퍼진다
        static let brisk = 2.25, pace = (0.90, 1.14)
        static let metGap = (0.4, 3.0), metSpeed = 15.0, stuck = 0.30, metBrisk = 1.9  // 몸이 되돌아와 닿거나 끝내 안 떨어지면 그대로 먹힌다
    }

    /// 바닥에 남았던 방울이 당겨져 미끄러지는 빠르기.
    enum Reel {
        static let near = 6.8, far = 2.7, most = 12.5, join = 1.1  // join: 이만큼 가까워지면 몸의 빠르기에 맞춘다
        static let gain = 16.0, wait = 0.02, start = 0.17, depthFollow = 6.0
        static let lean = 0.85, leanIn = 0.05, leanAt = 0.07, leanOut = 0.12  // 떠나기 전에 몸 쪽으로 기운다
        static let deep = 0.8, melt = 22.0, melted = 0.0015  // 이미 몸 밑에 깔린 것은 그 자리에서 섞인다
    }

    /// 답이 담기는 말풍선.
    enum Bubble {
        static let margin = Point(4, 3)                     // 물은 글보다 이만큼씩 넓다
        static let bead = (0.31, 0.43), beadLeast = 12.0    // 말풍선이 될 방울의 크기(큰 물방울 기준)와 가장 작은 반지름
        static let lie = 0.44, lieMost = 88.0               // 긴 답도 방울은 위쪽에 앉는다
        static let slow = 1.5                               // 퍼지고 모이는 물의 느린 시계
        static let opening = 0.9                            // 이때까지는 처음 퍼지는 중
        static let open = Point(12, 16), follow = Point(19, 10)      // 퍼지는 빠르기와, 글이 늘 때 따라가는 빠르기
        static let flatPower = 0.8, flatFrom = 0.34, flatOver = 0.56 // 도톰한 방울로 머물다 서서히 눕는다
        static let raised = (from: 0.88, over: 0.10)        // 다 퍼질 즈음 제자리에 맞는다
        static let inkAt = 0.985, inkRound = 0.2, ink = 0.45         // 글은 물이 다 깔린 뒤 떠오른다
        static let close = (pull: 420.0, drag: 34.0, size: 30.0, from: 0.04), closeRound = 1.25  // 글이 먼저 옅어지고 구슬로 모인다
        static let inkGone = 0.085
        static let suckOver = 0.46, suckPower = 1.5         // 처음엔 천천히, 닿기 바로 앞에서 가장 빠르게 끌려간다
        static let melted = 0.7, melt = 16.0                // 다 스민 자리까지의 깊이
        static let handOver = (least: 0.15, most: 0.28, uneven: 5.0, wide: 40.0)  // 큰 물방울이 구슬을 이어받는 때
        static let ball = (9.0, 19.0)
        static let hurry = (pull: 2600.0, drag: 96.0, size: 22.0, over: 0.085, power: 1.8)  // 화면을 떠날 때
    }
}
