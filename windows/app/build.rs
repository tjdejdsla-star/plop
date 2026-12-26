//! 실행 파일에 그림, 판 번호, 차림표(manifest)를 담는다.
use base64::{engine::general_purpose::STANDARD, Engine};
use std::path::Path;
use std::{env, fs};

/// 배율마다 또렷하게(PerMonitorV2), 새 모양의 글 칸(common controls 6), 긴 경로.
const MANIFEST: &str = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="plop" version="VERSION"/>
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
    <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
  </application></compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
  </windowsSettings></application>
</assembly>"#;

/// 화면이 뜨기 앞의 물방울 그림. 웹과 한 벌이라 그 조각에서 꺼낸다.
const DROP: &str = "../../server/web/desktop/drop.css";

fn drops() {
    println!("cargo:rerun-if-changed={DROP}");
    let css = fs::read_to_string(DROP).expect("물방울 그림이 없어요");
    let pictures = css.split("url(data:image/webp;base64,").skip(1).map(|s| s.split(')').next().unwrap_or(""));
    for (name, text) in ["light", "dark"].into_iter().zip(pictures) {
        let to = Path::new(&env::var("OUT_DIR").unwrap()).join(format!("drop-{name}.webp"));
        fs::write(to, STANDARD.decode(text).expect("물방울 그림을 읽지 못했어요")).unwrap();
    }
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=resources");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    drops();
    let mut res = winresource::WindowsResource::new();
    res.set("ProductName", "plop").set("FileDescription", "plop").set("LegalCopyright", "MIT License").set("OriginalFilename", "plop.exe");
    // 번호는 src/app/mod.rs 의 ICON, ICON_TURN 과 같게
    res.set_icon_with_id("resources/plop.ico", "1").set_icon_with_id("resources/plop-turn.ico", "2");
    res.set_manifest(&MANIFEST.replace("VERSION", &format!("{}.0", env::var("CARGO_PKG_VERSION").unwrap())));
    res.compile().expect("그림과 판 번호를 담지 못했어요");
}
