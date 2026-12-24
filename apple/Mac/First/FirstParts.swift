import AppKit
import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 처음 안내의 묶음: 굵은 이름과 흐린 한 줄, 그 아래 테를 두른 상자.
struct FirstSection<Content: View>: View {
    let title: String
    let sub: String?
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                Text(title).type(13, .semibold).foregroundStyle(Tone.text).accessibilityAddTraits(.isHeader)
                Spacer(minLength: 8)
                if let sub { Text(sub).type(12).foregroundStyle(Tone.faint).lineLimit(1) }
            }
            VStack(spacing: 0) { content }.firstBox()
        }
    }
}

extension View {
    func firstBox() -> some View {
        clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
            .overlay { RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(Tone.line, lineWidth: 1).allowsHitTesting(false) }
    }
}

struct FirstRule: View {
    var body: some View { Rectangle().fill(Tone.line).frame(height: 1).accessibilityHidden(true) }
}

struct FirstWords: View {
    let title: String
    let sub: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(title).type(14, .semibold).foregroundStyle(Tone.text).lineLimit(1)
            if let sub, !sub.isEmpty { Text(sub).type(12).foregroundStyle(Tone.faint).lineLimit(1).help(sub) }
        }
        .accessibilityElement(children: .combine)
    }
}

/// 이름과 뜻, 오른쪽에 고르는 것.
struct FirstRow<Control: View>: View {
    let title: String
    let sub: String
    @ViewBuilder let control: Control

    var body: some View {
        HStack(spacing: 12) {
            FirstWords(title: title, sub: sub)
            Spacer(minLength: 8)
            control
        }
        .padding(.horizontal, 16)
        .frame(height: 66)
    }
}

/// 테를 두른 작은 단추.
struct FirstButton: View {
    let words: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Text(words).type(13, .medium).foregroundStyle(Tone.text).lineLimit(1).fixedSize()
                .padding(.horizontal, 12)
                .frame(height: 30)
                .overlay { RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(Tone.deep, lineWidth: 1) }
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

struct FirstWait: View {
    let words: String

    var body: some View {
        HStack(spacing: 6) {
            ProgressView().controlSize(.small).scaleEffect(0.7).frame(width: 14, height: 14)
            Text(words).type(12).foregroundStyle(Tone.faint).lineLimit(1)
        }
    }
}

/// 이을 수 있는 AI 하나.
struct FirstEngine: View {
    let engine: PlopData.Engine
    let plop: Plop

    var body: some View {
        HStack(spacing: 12) {
            EngineDot(engine.ai.dot, side: 10).accessibilityHidden(true)
            FirstWords(title: isLocal ? say("내 Mac 안의 AI") : engine.name, sub: words)
            Spacer(minLength: 8)
            tail
        }
        .padding(.horizontal, 16)
        .frame(height: 50)
    }

    private var isLocal: Bool { engine.ai == .local }

    private var words: String? {
        switch engine.link {
        case .ready: return engine.line.map(Self.bare)
        case .signIn: return say("로그인 필요")
        case .install, .missing: break
        }
        return isLocal ? say("LM Studio 를 깔면 구독 없이 써요") : engine.line.map(Self.bare) ?? say("깔려 있지 않아요")
    }

    /// 한 줄짜리 자리라 끝의 마침표를 뗀다.
    private static func bare(_ line: String) -> String { line.trimmingCharacters(in: CharacterSet(charactersIn: ". ")) }

    @ViewBuilder private var tail: some View {
        if engine.link == .ready {
            HStack(spacing: 4) {
                Glyph(.check, 10, .bold)
                Text(say("쓸 수 있어요")).type(12)
            }
            .foregroundStyle(Tone.faint)
        } else if isLocal {
            FirstLocal()
        } else if engine.isBusy {
            FirstWait(words: engine.link == .install ? say("설치 중") : engine.ai == .codex ? say("ChatGPT 앱에서 로그인해 주세요") : say("기다리는 중"))
        } else {
            FirstButton(words: engine.fixLabel ?? (engine.link == .signIn ? say("로그인") : say("설치"))) {
                plop.connect(engine: engine.id, engine.fix ?? (engine.link == .signIn ? .login : .install))
            }
        }
    }
}

/// AI 가 하나도 없을 때의 큰 줄. 이으면 무엇을 쓰는지 말한다. 이 컴퓨터에 아직 없는 것도 줄은 있다.
struct FirstStarter: View {
    let ai: AI
    let engine: PlopData.Engine?
    let plop: Plop

    var body: some View {
        HStack(spacing: 12) {
            EngineDot(ai.dot, side: 10).accessibilityHidden(true)
            FirstWords(title: title, sub: engine?.link == .signIn ? say("로그인 필요") : sub)
            Spacer(minLength: 8)
            if ai == .local {
                FirstLocal()
            } else if engine?.isBusy == true {
                FirstWait(words: way == .login ? say("기다리는 중") : say("설치 중"))
            } else {
                FirstButton(words: engine?.fixLabel ?? (way == .login ? say("로그인") : say("설치"))) { plop.connect(engine: engine?.id ?? ai.rawValue, way) }
            }
        }
        .padding(.horizontal, 16)
        .frame(height: 66)
    }

    private var way: API.EngineAct { engine?.fix ?? (engine?.link == .signIn ? .login : .install) }

    /// Gemini 는 Antigravity 를 깔아 쓴다. 무엇을 까는지 이름으로 말한다.
    private var title: String {
        switch ai {
        case .gemini: "Antigravity"
        case .local: say("내 Mac 안의 AI")
        default: ai.name
        }
    }

    private var sub: String {
        switch ai {
        case .claude: say("Claude 구독")
        case .codex: say("ChatGPT 구독")
        case .gemini: say("Gemini · Google 계정")
        case .local: say("구독 없이 써요 · 조금 느려요")
        }
    }
}

/// 내 컴퓨터에서 도는 AI 는 프로그램부터 깔아야 한다.
private struct FirstLocal: View {
    @Environment(\.openURL) private var open

    var body: some View {
        FirstButton(words: say("알아보기")) { if let page = URL(string: "https://lmstudio.ai") { open(page) } }
    }
}

/// 프로젝트로 이을 폴더 하나.
struct FirstFolderRow: View {
    @Binding var folder: FirstChoices.Folder

    var body: some View {
        Button { folder.isOn.toggle() } label: {
            HStack(spacing: 10) {
                ZStack {
                    RoundedRectangle(cornerRadius: 5, style: .continuous).fill(folder.isOn ? Tone.text : .clear)
                    RoundedRectangle(cornerRadius: 5, style: .continuous).strokeBorder(folder.isOn ? Tone.text : Tone.trace, lineWidth: 1.4)
                    if folder.isOn { Glyph(.check, 10, .heavy).foregroundStyle(Tone.page) }
                }
                .frame(width: 18, height: 18)
                Glyph(.project, 13).foregroundStyle(Tone.faint)
                Text(folder.name).type(14, .medium).foregroundStyle(Tone.text).lineLimit(1).layoutPriority(1)
                Text(folder.shown).font(.system(size: 12, design: .monospaced)).foregroundStyle(Tone.trace).lineLimit(1).truncationMode(.tail).help(folder.shown)
                Spacer(minLength: 6)
            }
            .padding(.horizontal, 16)
            .frame(height: 42)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(folder.isOn ? .isSelected : [])
    }
}

/// 한 장의 바탕: 뒤를 어둡게 하고 가운데에 띄운다.
struct FirstPlate<Content: View>: View {
    let width: CGFloat
    @ViewBuilder let content: Content

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 16, style: .continuous)
        content
            .frame(width: width)
            .background { shape.fill(Tone.paper).shadow(color: .black.opacity(0.22), radius: 30, y: 18) }
            .overlay { shape.strokeBorder(Tone.line, lineWidth: 1).allowsHitTesting(false) }
            .clipShape(shape)
    }
}
