import LocalAuthentication

/// 이 기기의 주인인지 본다. 아주 넓은 권한을 켤 때만 쓴다.
enum Owner {
    /// 얼굴이나 지문, 아니면 암호. 암호를 걸지 않은 기기는 볼 것이 없어 지나간다.
    static func confirm(_ why: String) async -> Bool {
        let context = LAContext()
        var fault: NSError?
        guard context.canEvaluatePolicy(.deviceOwnerAuthentication, error: &fault) else { return fault?.code == LAError.passcodeNotSet.rawValue }
        return (try? await context.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: why)) ?? false
    }
}
