import SwiftUI

/// 작업 폴더를 훑는 자리.
public struct FolderView: View {
    private let path: String
    private let root: String

    public init(_ path: String, in root: String) {
        self.path = path
        self.root = root
    }

    public var body: some View { Later("파일") }
}

/// 파일 하나를 보고 고치는 자리.
public struct PageView: View {
    private let path: String
    private let root: String

    public init(_ path: String, in root: String) {
        self.path = path
        self.root = root
    }

    public var body: some View { Later("파일") }
}
