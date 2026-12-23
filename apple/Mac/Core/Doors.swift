import AppKit
import PlopData
import PlopScreens
import PlopStore

/// 창 밖에서 안으로 들어오는 문. 메뉴 막대, 노치, 알림, Dock 이 모두 이것으로 화면을 연다.
final class Doors {
    private let main: Studio
    private let computers: Computers
    private weak var front: Studio?
    private var open: () -> Void = {}

    init(main: Studio, computers: Computers) {
        self.main = main
        self.computers = computers
    }

    /// 닫힌 창을 여는 손은 SwiftUI 만 준다. 메뉴가 설 때마다 넘긴다.
    func meet(front: Studio?, open: @escaping () -> Void) {
        self.front = front
        self.open = open
    }

    /// 큰 창을 앞에 내고 그 화면으로.
    func go(_ place: Place? = nil) {
        open()
        NSApp.activate()
        if let place { main.go(place) }
    }

    func take(_ knock: Knock) {
        go()
        main.take(knock, computers.plop)
    }

    /// 지금 앞에 놓고 보는 스레드.
    var thread: Int? { NSApp.isActive ? (front ?? main).thread : nil }
}

extension Studio {
    /// 주소나 알림이 부른 것을 이 창에서 연다.
    func take(_ knock: Knock, _ plop: Plop?) {
        switch knock {
        case .place(let place): go(place)
        case .write(let text):
            go(.home)
            // 글이 없어도 커서는 둔다
            if text.isEmpty { plop?.pens[.home].isTyping = true } else { plop?.pens[.home].put(text) }
        case .pair, .torn: go(.pair)
        }
    }
}
