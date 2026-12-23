// plop 키 보관소 도우미 (vault-1210)
//
// Mac 열쇠고리에 키를 넣고 꺼내는 단 하나의 길. plop 서버(server.py)가 부를 때만 일한다.
// - 넣을 때 열쇠고리 항목의 접근 목록에 이 도우미만 둔다. 그래서 `security find-generic-password -w` 같은
//   명령이나 다른 프로그램이 꺼내려 하면 macOS 가 막는다(물어보는 창이 뜨거나 거절).
// - 꺼내기(get)·넣기(put)·빼기(del)는 부른 쪽이 진짜 plop 서버일 때만 한다.
//   부른 쪽 = 바로 위 프로세스. 그 프로세스가 (1) 정해 둔 서명(빌드 때 박음)의 파이썬이고
//   (2) 정해 둔 자리(빌드 때 박음)의 server.py 를 돌리며 (3) launchd 가 띄운 것이고
//   (4) 파이썬·dyld 끼워 넣기 환경 변수가 없어야 한다.
// - 키 값은 명령 줄에 오지 않는다(넣을 때 표준 입력, 꺼낼 때 표준 출력).
// - PARENT_REQ, PLOP_DIR 은 build.sh 가 만드는 Build.swift 에 있다.
// 끝 번호: 0 됨, 2 없음, 3 열쇠고리 잠김, 4 부른 쪽 거절, 5 그 밖의 문제, 6 쓰는 법 틀림
import Foundation
import Security
import Darwin

let SERVICE = "plop.keybox"

func say(_ s: String) { FileHandle.standardError.write((s + "\n").data(using: .utf8)!) }
func quit(_ code: Int32, _ msg: String) -> Never { say(msg); exit(code) }

// ---- 부른 쪽 살피기
func parentOf(_ pid: pid_t) -> pid_t? {
    var info = proc_bsdinfo()
    let size = Int32(MemoryLayout<proc_bsdinfo>.size)
    let n = proc_pidinfo(pid, PROC_PIDTBSDINFO, 0, &info, size)
    return n == size ? pid_t(info.pbi_ppid) : nil
}

func procArgs(_ pid: pid_t) -> (args: [String], env: [String])? {
    var mib: [Int32] = [CTL_KERN, KERN_ARGMAX]
    var argmax: Int32 = 0
    var sz = MemoryLayout<Int32>.size
    if sysctl(&mib, 2, &argmax, &sz, nil, 0) != 0 { return nil }
    var size = Int(argmax)
    var buf = [UInt8](repeating: 0, count: size)
    mib = [CTL_KERN, KERN_PROCARGS2, pid]
    if sysctl(&mib, 3, &buf, &size, nil, 0) != 0 || size < 4 { return nil }
    let argc = Int(buf.withUnsafeBytes { $0.load(as: Int32.self) })
    var i = 4
    while i < size && buf[i] != 0 { i += 1 }      // 실행 파일 경로
    while i < size && buf[i] == 0 { i += 1 }      // 채움
    var all: [String] = []
    var cur = i
    while cur < size {
        var e = cur
        while e < size && buf[e] != 0 { e += 1 }
        let s = String(decoding: buf[cur..<e], as: UTF8.self)
        if all.count >= argc && s.isEmpty { break }
        all.append(s)
        cur = e + 1
    }
    return (Array(all.prefix(argc)), Array(all.dropFirst(argc)))
}

func signedAs(_ pid: pid_t, _ reqText: String) -> Bool {
    var code: SecCode?
    let attrs = [kSecGuestAttributePid: NSNumber(value: pid)] as CFDictionary
    guard SecCodeCopyGuestWithAttributes(nil, attrs, [], &code) == errSecSuccess, let c = code else { return false }
    var req: SecRequirement?
    guard SecRequirementCreateWithString(reqText as CFString, [], &req) == errSecSuccess, let r = req else { return false }
    return SecCodeCheckValidity(c, [], r) == errSecSuccess
}

// PLOP_DIR 이 "~/" 로 시작하면(나눠 주는 판) 이 사용자의 집 폴더 기준. 집 자리는 환경 변수(HOME)가 아니라 계정 정보에서 읽는다.
func plopDir() -> String {
    guard PLOP_DIR.hasPrefix("~/") else { return PLOP_DIR }
    guard let pw = getpwuid(getuid()), let home = pw.pointee.pw_dir else { quit(5, "집 폴더를 알 수 없어요.") }
    return String(cString: home) + String(PLOP_DIR.dropFirst(1))
}

let SAFE_FLAGS: Set<String> = ["-u", "-B", "-I", "-s", "-E", "-O", "-OO"]
let BAD_ENV = ["DYLD_", "PYTHONPATH=", "PYTHONHOME=", "PYTHONSTARTUP=", "PYTHONINSPECT=", "PYTHONUSERBASE=",
               "PYTHONEXECUTABLE=", "PYTHONPLATLIBDIR=", "PYTHONBREAKPOINT=", "PYTHONWARNINGS="]

func checkCaller() {
    let ppid = getppid()
    guard ppid > 1, let pa = procArgs(ppid) else { quit(4, "부른 쪽을 알 수 없어요.") }
    guard signedAs(ppid, PARENT_REQ) else { quit(4, "plop 서버가 부른 것이 아니에요(서명).") }
    var k = 1
    while k < pa.args.count && SAFE_FLAGS.contains(pa.args[k]) { k += 1 }
    guard k < pa.args.count else { quit(4, "plop 서버가 부른 것이 아니에요(인자).") }
    let script = URL(fileURLWithPath: pa.args[k]).resolvingSymlinksInPath().path
    let want = URL(fileURLWithPath: plopDir() + "/server.py").resolvingSymlinksInPath().path
    guard script == want else { quit(4, "plop 서버가 부른 것이 아니에요(자리).") }
    guard parentOf(ppid) == 1 else { quit(4, "plop 서버가 부른 것이 아니에요(띄운 쪽).") }
    for e in pa.env where BAD_ENV.contains(where: { e.hasPrefix($0) }) {
        quit(4, "plop 서버가 부른 것이 아니에요(환경).")
    }
}

// ---- 열쇠고리
func codeFor(_ st: OSStatus) -> Int32 {
    switch st {
    case errSecItemNotFound: return 2
    case errSecInteractionNotAllowed, errSecAuthFailed, errSecNoDefaultKeychain: return 3
    default: say("열쇠고리 오류 \(st)"); return 5
    }
}

func base(_ name: String) -> [String: Any] {
    return [kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: SERVICE,
            kSecAttrAccount as String: name]
}

func put(_ name: String, _ value: Data) -> Int32 {
    var app: SecTrustedApplication?
    guard SecTrustedApplicationCreateFromPath(nil, &app) == errSecSuccess, let me = app else { return 5 }
    var access: SecAccess?
    guard SecAccessCreate(("plop " + name) as CFString, [me] as CFArray, &access) == errSecSuccess, let acc = access else { return 5 }
    let del = SecItemDelete(base(name) as CFDictionary)
    if del != errSecSuccess && del != errSecItemNotFound { return codeFor(del) }
    var q = base(name)
    q[kSecAttrLabel as String] = "plop " + name
    q[kSecValueData as String] = value
    q[kSecAttrAccess as String] = acc
    let st = SecItemAdd(q as CFDictionary, nil)
    return st == errSecSuccess ? 0 : codeFor(st)
}

func get(_ name: String) -> Int32 {
    var q = base(name)
    q[kSecReturnData as String] = true
    q[kSecMatchLimit as String] = kSecMatchLimitOne
    var out: CFTypeRef?
    let st = SecItemCopyMatching(q as CFDictionary, &out)
    guard st == errSecSuccess, let d = out as? Data else { return codeFor(st) }
    FileHandle.standardOutput.write(d)
    return 0
}

func del(_ name: String) -> Int32 {
    let st = SecItemDelete(base(name) as CFDictionary)
    return (st == errSecSuccess || st == errSecItemNotFound) ? 0 : codeFor(st)
}

func ping() -> Int32 {
    var kc: SecKeychain?
    guard SecKeychainCopyDefault(&kc) == errSecSuccess, let k = kc else { print("ok nokeychain"); return 3 }
    var status: SecKeychainStatus = 0
    guard SecKeychainGetStatus(k, &status) == errSecSuccess else { print("ok unknown"); return 0 }
    let unlocked = (status & SecKeychainStatus(kSecUnlockStateStatus)) != 0
    print(unlocked ? "ok unlocked" : "ok locked")
    return unlocked ? 0 : 3
}

// ---- 시작
SecKeychainSetUserInteractionAllowed(false)   // 이 도우미는 창을 띄우지 않는다. 잠겨 있으면 3 으로 끝낸다
let argv = CommandLine.arguments
guard argv.count >= 2 else { quit(6, "쓰는 법: plop-keyhelper ping | version | put <이름> | get <이름> | del <이름>") }
let cmd = argv[1]
if cmd == "ping" { exit(ping()) }
if cmd == "version" { print("plop-keyhelper 1\t" + plopDir()); exit(0) }
guard argv.count == 3, argv[2].range(of: "^[A-Za-z0-9_.-]{1,40}$", options: .regularExpression) != nil else {
    quit(6, "키 이름은 영문·숫자·.-_ 로 40자 안에서.")
}
let name = argv[2]
checkCaller()
switch cmd {
case "put":
    let v = FileHandle.standardInput.readDataToEndOfFile()
    guard !v.isEmpty, v.count <= 4096 else { quit(6, "키 값이 비었거나 너무 길어요.") }
    exit(put(name, v))
case "get": exit(get(name))
case "del": exit(del(name))
default: quit(6, "모르는 명령: " + cmd)
}
