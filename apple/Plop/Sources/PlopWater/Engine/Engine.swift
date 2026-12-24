import Foundation

/// 물방울의 움직임. 화면도 시계도 모르고, `step()` 한 번에 1/240초 나아간다. 같은 일을 시키면 늘 같은 결과가 나온다.
///
/// 몸짓은 물에 힘과 바라는 모양만 준다. 늘어나고 끊기고 출렁이는 것은 여기 식에서 나온다.
///  - 겉면의 떨림: 실제 물방울이 떠는 결. 작은 방울은 빨리, 큰 방울은 느리게 떤다.
///  - 겉면의 물결: 칸으로 나눈 파동(Ripples).
///  - 갈라짐과 합쳐짐: 목이 가늘어지다 끊기고 끊긴 자리가 되튄다. 거의 닿아서야 이어지고, 이어지면 묽게 빨려 든다.
nonisolated struct Engine: Sendable {
    // 바깥이 정한다.
    var stage = Stage()
    var rows: [Row] = []
    var dice: Dice
    /// 몸짓의 빠르기에 곱한다.
    var tempo = 1.0
    /// 말하는 소리의 크기(0~1).
    var voice = 0.0
    /// 참인 동안 방울들이 돈다. isRushed 면 빨리 모인다.
    var isWorking = false, isRushed = false
    /// 도는 모습: 참이면 고민하는 고리, 거짓이면 일하는 꼬리물기.
    var isPondering = false
    /// 끝난 일이 앉아 있던 줄. 없으면 마지막 줄.
    var finishedRow: Int?
    /// 글자를 모아 이미 만든 방울. 맡기는 몸짓이 이어받고 비운다.
    var letter: (at: Point, radius: Double)?
    /// 만진 자리(반지름 기준).
    var touched = Point.zero
    /// 말풍선이 퍼지기 시작하는 자리. 화면이 바뀌면 흘러가던 방울도 따라간다.
    var mouth = (at: Point.zero, radius: 0.0)

    // 지금 모습.
    var time = 0.0
    var body = Body()
    var drops: [Drop] = []
    var hand = Hand()
    var gloss = Point.zero
    var ripples = Ripples()
    /// 바깥이 읽어 가고 비운다.
    var news: [News] = []

    // 몸짓의 차례.
    var act: Act?, reaction: Act?
    var sides: [Side] = [], nextSides: [Side] = []
    /// 지금 하는 몸짓의 때와, 만진 뒤에 돌아갈 때.
    var situation = Situation.idle, resumed = Situation.idle
    var ear = Ear()
    var turning = Turning(), looks = Looks()
    var kins = 0

    // 이번 걸음의 힘과 뒤따르는 것들.
    var wish = Wish()
    var pace = 1.0
    var center = Point.zero
    var lure = Point.zero
    var kicks = Shape(), pushes = Point.zero
    var slosh = Point.zero, sloshing = Point.zero
    var kept = Shape()
    var share = 1.0, shocked = 0.0
    var trail = Trail()
    var heard = SIMD8<Double>(repeating: -1)
    var nextID = 1

    init(seed: Int) {
        dice = Dice(seed: seed)
        drops.reserveCapacity(Tuning.Drop.most + 1)
        sides.reserveCapacity(24)
        nextSides.reserveCapacity(24)
        news.reserveCapacity(32)
        rest(at: stage.home, radius: stage.rest)
    }

    /// 하던 것을 모두 거두고 그 자리에 가만히 놓는다. 반지름이 0 이면 없는 채로.
    mutating func rest(at place: Point, radius: Double) {
        act = nil; reaction = nil; ear = Ear(); letter = nil
        sides.removeAll(keepingCapacity: true); nextSides.removeAll(keepingCapacity: true)
        drops.removeAll(keepingCapacity: true); rows.removeAll(keepingCapacity: true)
        isWorking = false; isPondering = false; voice = 0; tempo = 1
        hand = Hand(); trail = Trail(); gloss = .zero; lure = .zero; slosh = .zero; sloshing = .zero
        kicks = Shape(); pushes = .zero; kept = Shape(); share = 1; shocked = 0
        ripples.calm(0)
        stage.home = place; center = place
        body = Body(at: place, radius: radius)
        body.isHidden = radius == 0
    }

    mutating func step() {
        time += Tuning.dt
        wish = Wish()
        breathe()
        live()
        soak()
        grow()
        move()
        bend()
        moveDrops()
        gloss += (wish.gloss - gloss) * Tuning.dt * Tuning.Body.gloss
        necks()
        ripples.step()
    }

    /// 가만히 숨만 쉬는 때.
    var isQuiet: Bool {
        act == nil && reaction == nil && sides.isEmpty && nextSides.isEmpty && !hand.isDragging && !hand.isPressing
            && hand.dent < 0.01 && !hasDropsOut && ripples.energy < 1e-3 && body.speed.length < 6
    }
}

/// 물방울이 사는 자리.
nonisolated struct Stage: Sendable, Equatable {
    var home = Point(195, 120), rest = Tuning.size
    /// 맡길 때 방울이 맺히는 자리(글 칸 안)와 글 칸의 윗변.
    var field = Point(104, 385), fieldTop = 360.0
    /// 떨어지는 방울이 들어오는 화면 맨 위.
    var sky = 0.0
    /// 갈라진 방울이 넘어가지 않는 자리.
    var walls = Walls()
    var rowRadius = 7.6

    struct Walls: Sendable, Equatable { var left = 0.0, right = 390.0, top = 0.0, bottom = 360.0 }
}

/// 일이 앉는 줄. drop 은 거기 앉아 있는 작은 방울.
nonisolated struct Row: Sendable {
    var at: Point
    var drop: Int?
}

/// 큰 물방울.
nonisolated struct Body: Sendable {
    var at = Point.zero, speed = Point.zero
    var depth = 0.0, sinking = 0.0
    var radius = 0.0, growth = 0.0
    var shape = Shape(), wobble = Shape(), swell = 1.0
    var isHidden = false

    init(at: Point = .zero, radius: Double = 0) { self.at = at; self.radius = radius }

    func reach(_ x: Double, _ y: Double, _ z: Double = 0) -> Double { radius * shape.reach(x, y, z) * swell }
}

/// 이번 걸음에 몸짓이 바라는 것. 걸음마다 새로 시작한다.
nonisolated struct Wish: Sendable {
    var offset = Point.zero, depth = 0.0
    var size = 1.0
    /// 큰 물방울에 남겨 둘 몫.
    var share = 1.0
    var shape = Shape()
    var gloss = Point.zero
    var pull = Tuning.Body.pull, drag = Tuning.Body.drag
    var thickness = 1.0
}

/// 바깥에 알리는 일.
nonisolated enum News: Sendable {
    /// 소리와 촉감이 붙는 때. radius 는 그 방울의 반지름.
    case felt(Cue, strength: Double, at: Point, radius: Double)
    case began(Gesture), ended(Gesture)
    /// 방울이 줄에 앉았다.
    case seated(row: Int)
    /// 돌아온 방울이 큰 물방울에 닿았다.
    case joined(drop: Int)
    /// 말풍선이 될 방울이 제자리에 멈췄다.
    case poured(drop: Int)
}

/// 겉면을 톡, 목이 끊김, 큰 몸에 합쳐짐, 섞이지 않고 살갗만 닿음, 줄에 앉음, 떨어져 닿음.
nonisolated enum Cue: Int, Sendable { case tap, snap, join, touch, seat, land }
