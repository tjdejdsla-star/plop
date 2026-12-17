// plop 한글 문서 쪽 그림 도우미 (플롭-840)
//
//   plop-hwpview <rhwp 폴더> <문서.hwp|hwpx> <나올 폴더> [최대 쪽 수]
//
// Mac 에 원래 있는 웹킷(WKWebView, 화면에 안 띄움)에서 rhwp(@rhwp/core, MIT)를 돌려 쪽마다 SVG 를 r00.svg, r01.svg … 로 쓰고,
// 같은 쪽들을 웹킷으로 찍어 preview.pdf(앱 보기 창용)를 만든 뒤 'pages <전체 쪽 수>' 를 찍는다. 크롬·node·파이썬 꾸러미가 없어도 된다. 글자 폭은 웹킷 캔버스로 잰다(rhwp 가 부르는 measureTextWidth).
// rhwp 폴더에는 rhwp.js 와 rhwp_bg.wasm 이 있어야 한다(docview.py 가 처음 쓸 때 받아 둔다).
// 파일은 plopdoc:// 자리로만 내준다: 웹 쪽에서는 이 폴더의 두 파일과 문서 하나만 보이고 바깥 주소로는 나가지 못한다.
// 끝 번호: 0 됨, 2 쓰는 법 틀림, 3 시간 넘김, 4 그리기 실패
import AppKit
import PDFKit
import WebKit

let argv = CommandLine.arguments
guard argv.count >= 4 else {
    FileHandle.standardError.write("쓰는 법: plop-hwpview <rhwp 폴더> <문서> <나올 폴더> [최대 쪽 수]\n".data(using: .utf8)!)
    exit(2)
}
let lib = URL(fileURLWithPath: argv[1], isDirectory: true)
let doc = URL(fileURLWithPath: argv[2])
let out = URL(fileURLWithPath: argv[3], isDirectory: true)
let maxPages = argv.count > 4 ? max(1, Int(argv[4]) ?? 40) : 40

let page = """
<!doctype html><meta charset="utf-8">
<script>addEventListener("error", e => { window.oops = (e.message || "불러오기 실패") + " " + ((e.target && e.target.src) || e.filename || "") }, true)</script>
<script type="module">
import init, { HwpDocument } from './rhwp.js';
const ctx = document.createElement('canvas').getContext('2d');
globalThis.measureTextWidth = (font, text) => { ctx.font = font; return ctx.measureText(text).width; };
window.run = async (most) => {
  await init();
  const d = new HwpDocument(new Uint8Array(await (await fetch('doc')).arrayBuffer()));
  const n = d.pageCount(), svgs = [];
  for (let i = 0; i < Math.min(n, most); i++) svgs.push(d.renderPageSvg(i));
  return { n, svgs };
};
</script>
"""

final class Files: NSObject, WKURLSchemeHandler {
    func webView(_ webView: WKWebView, start task: WKURLSchemeTask) {
        let name = task.request.url?.lastPathComponent ?? ""
        var body: Data?, type = "application/octet-stream"
        switch name {
        case "index.html": body = page.data(using: .utf8); type = "text/html"
        case "rhwp.js": body = try? Data(contentsOf: lib.appendingPathComponent(name)); type = "text/javascript"
        case "rhwp_bg.wasm": body = try? Data(contentsOf: lib.appendingPathComponent(name)); type = "application/wasm"
        case "doc": body = try? Data(contentsOf: doc)
        default: break
        }
        guard let body, let url = task.request.url else {
            task.didFailWithError(NSError(domain: "plop", code: 404)); return
        }
        task.didReceive(HTTPURLResponse(url: url, statusCode: 200, httpVersion: "HTTP/1.1",
                                        headerFields: ["Content-Type": type, "Content-Length": String(body.count)])!)
        task.didReceive(body)
        task.didFinish()
    }
    func webView(_ webView: WKWebView, stop task: WKURLSchemeTask) {}
}

final class Run: NSObject, WKNavigationDelegate {
    func webView(_ web: WKWebView, didFinish navigation: WKNavigation!) {
        web.callAsyncJavaScript("for (let i = 0; i < 400 && !window.run && !window.oops; i++) await new Promise(r => setTimeout(r, 50)); if (!window.run) throw new Error(\"준비 안 됨: \" + (window.oops || \"\")); return await window.run(most)", arguments: ["most": maxPages], in: nil, in: .page) { result in
            guard case .success(let v) = result, let d = v as? [String: Any], let svgs = d["svgs"] as? [String], !svgs.isEmpty else {
                if case .failure(let e) = result { FileHandle.standardError.write("그리기 실패: \((e as NSError).userInfo["WKJavaScriptExceptionMessage"] ?? e.localizedDescription)\n".data(using: .utf8)!) }
                exit(4)
            }
            do {
                try FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)
                for (i, s) in svgs.enumerated() {
                    try s.write(to: out.appendingPathComponent(String(format: "r%02d.svg", i)), atomically: true, encoding: .utf8)
                }
            } catch { exit(4) }
            let total = (d["n"] as? Int) ?? svgs.count
            // 쪽들을 위아래로 늘어놓고 한 쪽씩 PDF 로 찍어 한 파일로 묶는다(글자는 그대로 글자로 남는다).
            // 쪽 SVG 는 문서에서 나온 것이라 <img> 로만 붙인다: 그림 속 스크립트·이벤트는 돌지 않는다.
            web.callAsyncJavaScript("""
                document.body.style.margin = '0'; document.body.replaceChildren();
                const imgs = pages.map(b => { const i = new Image(); i.style.display = 'block'; i.src = 'data:image/svg+xml;base64,' + b; document.body.append(i); return i; });
                await Promise.all(imgs.map(i => i.decode()));
                return imgs.map(e => { const r = e.getBoundingClientRect(); return [r.top + scrollY, r.width, r.height]; });
                """, arguments: ["pages": svgs.map { Data($0.utf8).base64EncodedString() }], in: nil, in: .page) { r in
                guard case .success(let v) = r, let rects = v as? [[Double]], rects.count == svgs.count else { exit(4) }
                let pdf = PDFDocument()
                func next(_ i: Int) {
                    if i == rects.count {
                        guard pdf.write(to: out.appendingPathComponent("preview.pdf")) else { exit(4) }
                        print("pages \(total)"); exit(0)
                    }
                    let c = WKPDFConfiguration()
                    c.rect = CGRect(x: 0, y: rects[i][0], width: rects[i][1], height: rects[i][2])
                    web.createPDF(configuration: c) { res in
                        guard case .success(let data) = res, let one = PDFDocument(data: data), let pg = one.page(at: 0) else { exit(4) }
                        pdf.insert(pg, at: pdf.pageCount)
                        next(i + 1)
                    }
                }
                next(0)
            }
        }
    }
    func webView(_ web: WKWebView, didFail navigation: WKNavigation!, withError error: Error) { exit(4) }
    func webView(_ web: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) { exit(4) }
}

let app = NSApplication.shared
app.setActivationPolicy(.prohibited)   // Dock 아이콘·메뉴 막대 없이
let conf = WKWebViewConfiguration()
conf.websiteDataStore = .nonPersistent()
let files = Files(), run = Run()
conf.setURLSchemeHandler(files, forURLScheme: "plopdoc")
let web = WKWebView(frame: NSRect(x: 0, y: 0, width: 800, height: 600), configuration: conf)
let window = NSWindow(contentRect: web.frame, styleMask: [.borderless], backing: .buffered, defer: true)
window.contentView = web   // 창에 붙여야 웹킷이 스크립트를 멈추지 않는다(화면에는 띄우지 않음)
web.navigationDelegate = run
// 바깥으로는 아무것도 못 나가게: plopdoc: 과 data: 말고는 모두 막는다(문서 속 그림 주소가 밖을 가리켜도)
let rules = #"[{"trigger":{"url-filter":".*"},"action":{"type":"block"}},{"trigger":{"url-filter":"^plopdoc:"},"action":{"type":"ignore-previous-rules"}},{"trigger":{"url-filter":"^data:"},"action":{"type":"ignore-previous-rules"}}]"#
WKContentRuleListStore.default().compileContentRuleList(forIdentifier: "plop-hwpview-offline", encodedContentRuleList: rules) { list, _ in
    guard let list else { FileHandle.standardError.write("막기 규칙을 못 만들었어요\n".data(using: .utf8)!); exit(4) }
    conf.userContentController.add(list)
    web.load(URLRequest(url: URL(string: "plopdoc://doc/index.html")!))
}
DispatchQueue.main.asyncAfter(deadline: .now() + 90) {
    FileHandle.standardError.write("시간 넘김\n".data(using: .utf8)!)
    exit(3)
}
app.run()
