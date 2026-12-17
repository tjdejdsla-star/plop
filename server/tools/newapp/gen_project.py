#!/usr/bin/env python3
"""새 아이폰·맥(SwiftUI) 앱 틀을 만든다. xcodegen·brew 없이 Xcode 만 있으면 된다.

  python3 gen_project.py --dir 폴더 --target 영문이름 --name "보이는 이름" --bundle app.x.y --team ABCDE12345 [--caps homekit,push] [--platform mac [--menubar]]

- 프로젝트는 '폴더 그대로 묶기'(Xcode 16+ PBXFileSystemSynchronizedRootGroup)라서
  <target>/ 안에 .swift 파일을 더하기만 하면 따로 프로젝트 파일을 고치지 않아도 빌드에 들어간다.
- 이미 있는 파일은 덮어쓰지 않는다(프로젝트 파일만 --force 로 다시 만든다).
"""
import argparse
import hashlib
import json
import os
import re
import sys

CAPS = {
    # 이름: (entitlements, Info 설명 키들)
    "homekit": ({"com.apple.developer.homekit": True},
                {"NSHomeKitUsageDescription": "집의 조명과 기기를 다루기 위해 홈 데이터를 써요."}),
    "healthkit": ({"com.apple.developer.healthkit": True, "com.apple.developer.healthkit.access": []},
                  {"NSHealthShareUsageDescription": "건강 기록을 읽어 보여 주기 위해 써요.",
                   "NSHealthUpdateUsageDescription": "건강 기록을 남기기 위해 써요."}),
    "push": ({"aps-environment": "development"}, {}),
    "icloud": ({"com.apple.developer.icloud-container-identifiers": [],
                "com.apple.developer.ubiquity-kvstore-identifier": "$(TeamIdentifierPrefix)$(CFBundleIdentifier)"}, {}),
    "camera": ({}, {"NSCameraUsageDescription": "사진을 찍기 위해 카메라를 써요."}),
    "photos": ({}, {"NSPhotoLibraryUsageDescription": "사진을 고르기 위해 사진 보관함을 써요."}),
    "location": ({}, {"NSLocationWhenInUseUsageDescription": "지금 있는 곳을 알기 위해 위치를 써요."}),
    "mic": ({}, {"NSMicrophoneUsageDescription": "소리를 녹음하기 위해 마이크를 써요."}),
    "notifications": ({}, {}),
}


def oid(*parts):
    return hashlib.md5(("|".join(parts)).encode()).hexdigest()[:24].upper()


def q(v):
    """pbxproj 값 따옴표."""
    s = str(v)
    if re.fullmatch(r"[A-Za-z0-9_./]+", s) and s:
        return s
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def settings_block(d, indent="\t\t\t\t"):
    out = []
    for k in sorted(d):
        v = d[k]
        if isinstance(v, list):
            out.append("%s%s = (\n%s\n%s);" % (indent, k, "\n".join(indent + "\t" + q(x) + "," for x in v), indent))
        else:
            out.append("%s%s = %s;" % (indent, k, q(v)))
    return "\n".join(out)


def plist_value(v, ind):
    pad = "\t" * ind
    if v is True:
        return pad + "<true/>"
    if v is False:
        return pad + "<false/>"
    if isinstance(v, list):
        if not v:
            return pad + "<array/>"
        return pad + "<array>\n" + "\n".join(plist_value(x, ind + 1) for x in v) + "\n" + pad + "</array>"
    s = str(v).replace("&", "&amp;").replace("<", "&lt;")
    return pad + "<string>%s</string>" % s


def write_if_absent(path, text):
    if os.path.exists(path):
        return False
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)
    return True


SHOTS_IOS = """import Foundation

/// 화면 찍기용. `newapp.sh shot <폴더> --screens "목록,적기"` 가 `-demo -screen 적기` 를 붙여 켠다.
/// demo 면 저장된 자료 대신 예시 자료로, screen 이 있으면 그 화면을 바로 연다.
enum Shots {
    static let demo = ProcessInfo.processInfo.arguments.contains("-demo")
    static let screen = UserDefaults.standard.string(forKey: "screen") ?? ""
}
"""

SHOTS_MAC = """import SwiftUI

/// 화면 찍기용. `newapp.sh shot <폴더>` 가 `-shots <폴더>` 를 붙여 켜면 아래 화면들을 밝게·어둡게 그려 저장하고 끝난다.
/// 메뉴 막대 앱도, 화면 녹화 권한이 없어도 된다. 앱 화면마다 예시 자료를 넣어 한 줄씩 더한다.
enum Shots {
    @MainActor static var screens: [(name: String, view: AnyView)] {
        [
            ("첫 화면", AnyView(ContentView())),
        ]
    }

    static func runIfAsked() {
        guard let dir = UserDefaults.standard.string(forKey: "shots") else { return }
        DispatchQueue.main.async { Task { @MainActor in await save(to: dir); exit(0) } }
    }

    @MainActor private static func save(to dir: String) async {
        for (name, view) in screens {
            for (tag, look) in [("", NSAppearance.Name.aqua), (" 어둡게", .darkAqua)] {
                let host = NSHostingView(rootView: view.background(Color(nsColor: .windowBackgroundColor)))
                let win = NSWindow(contentRect: .init(x: -9000, y: -9000, width: 10, height: 10), styleMask: [.titled], backing: .buffered, defer: false)
                win.isReleasedWhenClosed = false
                win.appearance = NSAppearance(named: look)
                win.contentView = host
                win.setContentSize(host.fittingSize)
                win.orderBack(nil)
                try? await Task.sleep(for: .milliseconds(600))
                guard let rep = host.bitmapImageRepForCachingDisplay(in: host.bounds) else { continue }
                host.cacheDisplay(in: host.bounds, to: rep)
                try? rep.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: dir).appendingPathComponent(name + tag + ".png"))
                win.close()
            }
        }
    }
}
"""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--dir", required=True)
    ap.add_argument("--target", required=True)
    ap.add_argument("--name", required=True)
    ap.add_argument("--bundle", required=True)
    ap.add_argument("--team", default="")
    ap.add_argument("--caps", default="")
    ap.add_argument("--ios", default="18.0")
    ap.add_argument("--platform", choices=("ios", "mac"), default="ios")
    ap.add_argument("--macos", default="14.0")
    ap.add_argument("--menubar", action="store_true", help="메뉴 막대에만 사는 맥 앱(Dock 아이콘 없음)")
    ap.add_argument("--force", action="store_true", help="프로젝트 파일을 다시 만든다(소스는 그대로)")
    a = ap.parse_args()

    if not re.fullmatch(r"[A-Za-z][A-Za-z0-9]*", a.target):
        sys.exit("target 은 영문자로 시작하는 영문·숫자만 돼요: %r" % a.target)
    caps = [c.strip().lower() for c in a.caps.split(",") if c.strip()]
    unknown = [c for c in caps if c not in CAPS]
    if unknown:
        sys.exit("모르는 기능: %s (쓸 수 있는 것: %s)" % (", ".join(unknown), ", ".join(sorted(CAPS))))

    mac = a.platform == "mac"
    if a.menubar and not mac:
        sys.exit("--menubar 는 맥 앱(--platform mac)에서만 돼요")
    root = os.path.abspath(a.dir)
    T = a.target
    src = os.path.join(root, T)
    proj = os.path.join(root, T + ".xcodeproj")
    os.makedirs(src, exist_ok=True)

    # ---- 소스 틀 (있으면 건드리지 않음)
    title = json.dumps(a.name, ensure_ascii=False)
    if a.menubar:
        scene = f"""        MenuBarExtra {{
            ContentView()
        }} label: {{
            Text({title})
        }}
        .menuBarExtraStyle(.window)"""
    else:
        scene = """        WindowGroup {
            ContentView()
        }"""
    start = "\n    init() { Shots.runIfAsked() }\n" if mac else ""
    write_if_absent(os.path.join(src, T + "App.swift"), f"""import SwiftUI

@main
struct {T}App: App {{{start}
    var body: some Scene {{
{scene}
    }}
}}
""")
    write_if_absent(os.path.join(src, "Shots.swift"), SHOTS_MAC if mac else SHOTS_IOS)
    write_if_absent(os.path.join(src, "ContentView.swift"), f"""import SwiftUI

struct ContentView: View {{
    var body: some View {{
        VStack(spacing: 12) {{
            Text({title})
                .font(.title2.weight(.semibold))
        }}
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }}
}}

#Preview {{
    ContentView()
}}
""")
    write_if_absent(os.path.join(src, "Assets.xcassets", "Contents.json"),
                    '{\n  "info" : {\n    "author" : "xcode",\n    "version" : 1\n  }\n}\n')
    if mac:
        images = [{"idiom": "mac", "scale": "%dx" % x, "size": "%dx%d" % (n, n)} for n in (16, 32, 128, 256, 512) for x in (1, 2)]
    else:
        images = [{"idiom": "universal", "platform": "ios", "size": "1024x1024"}]
    write_if_absent(os.path.join(src, "Assets.xcassets", "AppIcon.appiconset", "Contents.json"),
                    json.dumps({"images": images, "info": {"author": "xcode", "version": 1}}, indent=2) + "\n")
    write_if_absent(os.path.join(src, "Assets.xcassets", "AccentColor.colorset", "Contents.json"),
                    '{\n  "colors" : [\n    {\n      "idiom" : "universal"\n    }\n  ],\n  "info" : {\n    "author" : "xcode",\n    "version" : 1\n  }\n}\n')
    write_if_absent(os.path.join(root, ".gitignore"),
                    "build/\nDerivedData/\n*.xcuserstate\nxcuserdata/\n.DS_Store\n*.ipa\n*.xcarchive\n")

    # ---- 기능(entitlements, 설명 문구)
    ent, info = {}, {}
    for c in caps:
        e, i = CAPS[c]
        ent.update(e)
        info.update(i)
    ent_rel = ""
    if ent:
        ent_rel = "%s/%s.entitlements" % (T, T)
        body = "\n".join("\t<key>%s</key>\n%s" % (k, plist_value(v, 1)) for k, v in ent.items())
        ent_path = os.path.join(root, ent_rel)
        if not os.path.exists(ent_path) or a.force:
            with open(ent_path, "w", encoding="utf-8") as f:
                f.write('<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" '
                        '"http://www.apple.com/DTDs/PropertyList-1.0.dtd">\n<plist version="1.0">\n<dict>\n%s\n</dict>\n</plist>\n' % body)

    # ---- 프로젝트 파일
    pbx = os.path.join(proj, "project.pbxproj")
    if os.path.exists(pbx) and not a.force:
        print("프로젝트 파일이 이미 있어 그대로 둬요: %s" % pbx)
    else:
        I = lambda n: oid(a.bundle, n)
        PRODUCT, SRCG, FW, MAIN, PRODS, TGT, SRCP, RESP, PROJ = (I(x) for x in
            ("product", "srcgroup", "frameworks", "main", "products", "target", "sources", "resources", "project"))
        PDBG, PREL, TDBG, TREL, TLIST, PLIST = (I(x) for x in ("pdbg", "prel", "tdbg", "trel", "tlist", "plist"))

        common_proj = {
            "ALWAYS_SEARCH_USER_PATHS": "NO",
            "ASSETCATALOG_COMPILER_GENERATE_SWIFT_ASSET_SYMBOL_EXTENSIONS": "YES",
            "CLANG_ENABLE_MODULES": "YES",
            "CLANG_ENABLE_OBJC_ARC": "YES",
            "COPY_PHASE_STRIP": "NO",
            "ENABLE_STRICT_OBJC_MSGSEND": "YES",
            "ENABLE_USER_SCRIPT_SANDBOXING": "YES",
            "GCC_C_LANGUAGE_STANDARD": "gnu17",
            "IPHONEOS_DEPLOYMENT_TARGET": a.ios,
            "LOCALIZATION_PREFERS_STRING_CATALOGS": "YES",
            "MTL_FAST_MATH": "YES",
            "SDKROOT": "iphoneos",
            "SWIFT_EMIT_LOC_STRINGS": "YES",
        }
        if mac:
            del common_proj["IPHONEOS_DEPLOYMENT_TARGET"]
            common_proj.update(SDKROOT="macosx", MACOSX_DEPLOYMENT_TARGET=a.macos)
        pdbg = dict(common_proj, DEBUG_INFORMATION_FORMAT="dwarf", ENABLE_TESTABILITY="YES", GCC_OPTIMIZATION_LEVEL="0",
                    ONLY_ACTIVE_ARCH="YES", SWIFT_ACTIVE_COMPILATION_CONDITIONS="DEBUG $(inherited)",
                    SWIFT_OPTIMIZATION_LEVEL="-Onone", MTL_ENABLE_DEBUG_INFO="INCLUDE_SOURCE")
        prel = dict(common_proj, DEBUG_INFORMATION_FORMAT="dwarf-with-dsym", ENABLE_NS_ASSERTIONS="NO",
                    SWIFT_COMPILATION_MODE="wholemodule", VALIDATE_PRODUCT="YES", MTL_ENABLE_DEBUG_INFO="NO")
        tgt = {
            "ASSETCATALOG_COMPILER_APPICON_NAME": "AppIcon",
            "ASSETCATALOG_COMPILER_GLOBAL_ACCENT_COLOR_NAME": "AccentColor",
            "CODE_SIGN_STYLE": "Automatic",
            "CURRENT_PROJECT_VERSION": "1",
            "ENABLE_PREVIEWS": "YES",
            "GENERATE_INFOPLIST_FILE": "YES",
            "INFOPLIST_KEY_CFBundleDisplayName": a.name,
            "INFOPLIST_KEY_ITSAppUsesNonExemptEncryption": "NO",
            "INFOPLIST_KEY_UIApplicationSceneManifest_Generation": "YES",
            "INFOPLIST_KEY_UIApplicationSupportsIndirectInputEvents": "YES",
            "INFOPLIST_KEY_UILaunchScreen_Generation": "YES",
            "INFOPLIST_KEY_UISupportedInterfaceOrientations": "UIInterfaceOrientationPortrait",
            "LD_RUNPATH_SEARCH_PATHS": ["$(inherited)", "@executable_path/Frameworks"],
            "MARKETING_VERSION": "1.0",
            "PRODUCT_BUNDLE_IDENTIFIER": a.bundle,
            "PRODUCT_NAME": "$(TARGET_NAME)",
            "SWIFT_EMIT_LOC_STRINGS": "YES",
            "SWIFT_VERSION": "5.0",
            "TARGETED_DEVICE_FAMILY": "1",
        }
        if mac:
            for k in [k for k in tgt if k.startswith("INFOPLIST_KEY_UI")] + ["TARGETED_DEVICE_FAMILY", "INFOPLIST_KEY_ITSAppUsesNonExemptEncryption"]:
                del tgt[k]
            tgt.update(LD_RUNPATH_SEARCH_PATHS=["$(inherited)", "@executable_path/../Frameworks"], COMBINE_HIDPI_IMAGES="YES",
                       ENABLE_HARDENED_RUNTIME="YES")
            if a.menubar:
                tgt["INFOPLIST_KEY_LSUIElement"] = "YES"
            if not a.team:
                tgt.update(CODE_SIGN_STYLE="Manual", CODE_SIGN_IDENTITY="-")
        if a.team:
            tgt["DEVELOPMENT_TEAM"] = a.team
        if ent_rel:
            tgt["CODE_SIGN_ENTITLEMENTS"] = ent_rel
        for k, v in info.items():
            tgt["INFOPLIST_KEY_" + k] = v

        text = f"""// !$*UTF8*$!
{{
	archiveVersion = 1;
	classes = {{
	}};
	objectVersion = 77;
	objects = {{

/* Begin PBXFileReference section */
		{PRODUCT} /* {T}.app */ = {{isa = PBXFileReference; explicitFileType = wrapper.application; includeInIndex = 0; path = {T}.app; sourceTree = BUILT_PRODUCTS_DIR; }};
/* End PBXFileReference section */

/* Begin PBXFileSystemSynchronizedRootGroup section */
		{SRCG} /* {T} */ = {{isa = PBXFileSystemSynchronizedRootGroup; path = {T}; sourceTree = "<group>"; }};
/* End PBXFileSystemSynchronizedRootGroup section */

/* Begin PBXFrameworksBuildPhase section */
		{FW} /* Frameworks */ = {{
			isa = PBXFrameworksBuildPhase;
			buildActionMask = 2147483647;
			files = (
			);
			runOnlyForDeploymentPostprocessing = 0;
		}};
/* End PBXFrameworksBuildPhase section */

/* Begin PBXGroup section */
		{MAIN} = {{
			isa = PBXGroup;
			children = (
				{SRCG} /* {T} */,
				{PRODS} /* Products */,
			);
			sourceTree = "<group>";
		}};
		{PRODS} /* Products */ = {{
			isa = PBXGroup;
			children = (
				{PRODUCT} /* {T}.app */,
			);
			name = Products;
			sourceTree = "<group>";
		}};
/* End PBXGroup section */

/* Begin PBXNativeTarget section */
		{TGT} /* {T} */ = {{
			isa = PBXNativeTarget;
			buildConfigurationList = {TLIST};
			buildPhases = (
				{SRCP} /* Sources */,
				{FW} /* Frameworks */,
				{RESP} /* Resources */,
			);
			buildRules = (
			);
			dependencies = (
			);
			fileSystemSynchronizedGroups = (
				{SRCG} /* {T} */,
			);
			name = {T};
			packageProductDependencies = (
			);
			productName = {T};
			productReference = {PRODUCT} /* {T}.app */;
			productType = "com.apple.product-type.application";
		}};
/* End PBXNativeTarget section */

/* Begin PBXProject section */
		{PROJ} /* Project object */ = {{
			isa = PBXProject;
			attributes = {{
				BuildIndependentTargetsInParallel = 1;
				LastSwiftUpdateCheck = 2700;
				LastUpgradeCheck = 2700;
				TargetAttributes = {{
					{TGT} = {{
						CreatedOnToolsVersion = 27.0;
					}};
				}};
			}};
			buildConfigurationList = {PLIST};
			developmentRegion = ko;
			hasScannedForEncodings = 0;
			knownRegions = (
				ko,
				en,
				Base,
			);
			mainGroup = {MAIN};
			minimizedProjectReferenceProxies = 1;
			preferredProjectObjectVersion = 77;
			productRefGroup = {PRODS} /* Products */;
			projectDirPath = "";
			projectRoot = "";
			targets = (
				{TGT} /* {T} */,
			);
		}};
/* End PBXProject section */

/* Begin PBXResourcesBuildPhase section */
		{RESP} /* Resources */ = {{
			isa = PBXResourcesBuildPhase;
			buildActionMask = 2147483647;
			files = (
			);
			runOnlyForDeploymentPostprocessing = 0;
		}};
/* End PBXResourcesBuildPhase section */

/* Begin PBXSourcesBuildPhase section */
		{SRCP} /* Sources */ = {{
			isa = PBXSourcesBuildPhase;
			buildActionMask = 2147483647;
			files = (
			);
			runOnlyForDeploymentPostprocessing = 0;
		}};
/* End PBXSourcesBuildPhase section */

/* Begin XCBuildConfiguration section */
		{PDBG} /* Debug */ = {{
			isa = XCBuildConfiguration;
			buildSettings = {{
{settings_block(pdbg)}
			}};
			name = Debug;
		}};
		{PREL} /* Release */ = {{
			isa = XCBuildConfiguration;
			buildSettings = {{
{settings_block(prel)}
			}};
			name = Release;
		}};
		{TDBG} /* Debug */ = {{
			isa = XCBuildConfiguration;
			buildSettings = {{
{settings_block(tgt)}
			}};
			name = Debug;
		}};
		{TREL} /* Release */ = {{
			isa = XCBuildConfiguration;
			buildSettings = {{
{settings_block(tgt)}
			}};
			name = Release;
		}};
/* End XCBuildConfiguration section */

/* Begin XCConfigurationList section */
		{TLIST} /* Build configuration list for PBXNativeTarget "{T}" */ = {{
			isa = XCConfigurationList;
			buildConfigurations = (
				{TDBG} /* Debug */,
				{TREL} /* Release */,
			);
			defaultConfigurationIsVisible = 0;
			defaultConfigurationName = Release;
		}};
		{PLIST} /* Build configuration list for PBXProject "{T}" */ = {{
			isa = XCConfigurationList;
			buildConfigurations = (
				{PDBG} /* Debug */,
				{PREL} /* Release */,
			);
			defaultConfigurationIsVisible = 0;
			defaultConfigurationName = Release;
		}};
/* End XCConfigurationList section */
	}};
	rootObject = {PROJ} /* Project object */;
}}
"""
        os.makedirs(proj, exist_ok=True)
        with open(pbx, "w", encoding="utf-8") as f:
            f.write(text)
        scheme_dir = os.path.join(proj, "xcshareddata", "xcschemes")
        os.makedirs(scheme_dir, exist_ok=True)
        ref = f"""<BuildableReference BuildableIdentifier = "primary" BlueprintIdentifier = "{TGT}" BuildableName = "{T}.app" BlueprintName = "{T}" ReferencedContainer = "container:{T}.xcodeproj"></BuildableReference>"""
        with open(os.path.join(scheme_dir, T + ".xcscheme"), "w", encoding="utf-8") as f:
            f.write(f"""<?xml version="1.0" encoding="UTF-8"?>
<Scheme LastUpgradeVersion = "2700" version = "1.7">
   <BuildAction parallelizeBuildables = "YES" buildImplicitDependencies = "YES">
      <BuildActionEntries>
         <BuildActionEntry buildForTesting = "YES" buildForRunning = "YES" buildForProfiling = "YES" buildForArchiving = "YES" buildForAnalyzing = "YES">
            {ref}
         </BuildActionEntry>
      </BuildActionEntries>
   </BuildAction>
   <TestAction buildConfiguration = "Debug" selectedDebuggerIdentifier = "Xcode.DebuggerFoundation.Debugger.LLDB" selectedLauncherIdentifier = "Xcode.DebuggerFoundation.Launcher.LLDB" shouldUseLaunchSchemeArgsEnv = "YES">
   </TestAction>
   <LaunchAction buildConfiguration = "Debug" selectedDebuggerIdentifier = "Xcode.DebuggerFoundation.Debugger.LLDB" selectedLauncherIdentifier = "Xcode.DebuggerFoundation.Launcher.LLDB" launchStyle = "0" useCustomWorkingDirectory = "NO" ignoresPersistentStateOnLaunch = "NO" debugDocumentVersioning = "YES" debugServiceExtension = "internal" allowLocationSimulation = "YES">
      <BuildableProductRunnable runnableDebuggingMode = "0">
         {ref}
      </BuildableProductRunnable>
   </LaunchAction>
   <ProfileAction buildConfiguration = "Release" shouldUseLaunchSchemeArgsEnv = "YES" savedToolIdentifier = "" useCustomWorkingDirectory = "NO" debugDocumentVersioning = "YES">
      <BuildableProductRunnable runnableDebuggingMode = "0">
         {ref}
      </BuildableProductRunnable>
   </ProfileAction>
   <AnalyzeAction buildConfiguration = "Debug">
   </AnalyzeAction>
   <ArchiveAction buildConfiguration = "Release" revealArchiveInOrganizer = "YES">
   </ArchiveAction>
</Scheme>
""")
        print("프로젝트 파일을 만들었어요: %s" % pbx)

    meta = {"target": T, "name": a.name, "bundle": a.bundle, "team": a.team, "caps": caps, "platform": a.platform}
    with open(os.path.join(root, ".newapp.json"), "w", encoding="utf-8") as f:
        json.dump(meta, f, ensure_ascii=False, indent=1)


if __name__ == "__main__":
    main()
