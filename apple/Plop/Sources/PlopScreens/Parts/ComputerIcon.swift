import PlopDesign

nonisolated extension Icon {
    /// 이름으로 짐작한 컴퓨터의 그림. 모르면 화면 하나다.
    static func computer(_ name: String) -> Icon {
        let name = name.lowercased().filter { $0.isLetter || $0.isNumber }
        let families: [(words: [String], icon: Icon)] = [
            (["macbook", "맥북"], .notebook), (["imac", "아이맥"], .desktop),
            (["macmini", "맥미니"], .mini), (["macstudio", "맥스튜디오"], .studio), (["macpro", "맥프로"], .tower),
        ]
        return families.first { $0.words.contains(where: name.contains) }?.icon ?? .mac
    }
}
