#if os(iOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 공유 창. 링크는 왜 담는지 한 줄을 붙여 메모에 담고, 글과 파일은 plop 에 보낸다.
public struct ShareSheet: View {
    @State private var sharing: Sharing
    @FocusState private var isWriting: Bool

    public init(_ sharing: Sharing) { _sharing = State(initialValue: sharing) }

    private var isMemo: Bool { sharing.kind == .memo }

    public var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text(isMemo ? say("메모에 담기") : say("plop 에 보내기")).font(.system(size: 13, weight: .medium)).tracking(0.6).foregroundStyle(.secondary)
                Spacer()
                Button(say("취소")) { sharing.cancel() }.font(.system(size: 15)).foregroundStyle(.primary)
            }
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    if isMemo { memo } else { line }
                }
            }
            .scrollBounceBehavior(.basedOnSize)
            Spacer(minLength: 16)
            foot
        }
        .padding(.horizontal, 22)
        .padding(.top, 22)
        .padding(.bottom, 18)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(Color(uiColor: .systemBackground))
    }

    // MARK: 링크

    @ViewBuilder private var memo: some View {
        if let link = sharing.links.first {
            VStack(alignment: .leading, spacing: 4) {
                Text(link.host()?.replacing("www.", with: "") ?? say("링크")).font(.system(size: 15, weight: .semibold)).foregroundStyle(.primary)
                Text(link.absoluteString).font(.system(size: 13)).foregroundStyle(.secondary).lineLimit(2).truncationMode(.middle)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(14)
            .background(.primary.opacity(0.05), in: .rect(cornerRadius: 14, style: .continuous))
            .accessibilityElement(children: .combine)
            .padding(.top, 16)
        }
        TextField(say("왜 담는지 한 줄 (비워 둬도 돼요)"), text: $sharing.note, axis: .vertical)
            .font(.system(size: 17)).tracking(-0.2).lineSpacing(4).lineLimit(1...6)
            .textFieldStyle(.plain)
            .focused($isWriting)
            .submitLabel(.done)
            .padding(.top, 18)
        Text(say("적은 말은 메모 맨 위에 남고, plop 이 이 링크를 곱씹을 때 함께 읽어요.")).font(.system(size: 13)).foregroundStyle(.secondary).padding(.top, 8)
    }

    // MARK: 글과 파일

    @ViewBuilder private var line: some View {
        TextField(say("보낼 글"), text: $sharing.note, axis: .vertical)
            .font(.system(size: 18)).tracking(-0.2).lineSpacing(5).lineLimit((sharing.files.isEmpty ? 3 : 1)...14)
            .textFieldStyle(.plain)
            .focused($isWriting)
            .padding(.top, 16)
        VStack(alignment: .leading, spacing: 10) { ForEach(sharing.files, id: \.url) { row($0) } }.padding(.top, 18)
    }

    private func row(_ file: FileOnDisk) -> some View {
        HStack(spacing: 12) {
            Group {
                if let thumb = sharing.thumbs[file.url] { Image(uiImage: thumb).resizable().scaledToFill() } else { Glyph(icon(file)).foregroundStyle(.secondary) }
            }
            .frame(width: 44, height: 44)
            .background(.primary.opacity(0.05))
            .clipShape(.rect(cornerRadius: 10, style: .continuous))
            .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(file.name).font(.system(size: 15, weight: .semibold)).lineLimit(1).truncationMode(.middle)
                if let weight = weight(file.url) { Text(weight).font(.system(size: 13)).foregroundStyle(.secondary) }
            }
            Spacer(minLength: 0)
            Button { sharing.drop(file) } label: {
                Glyph(.close, 13).foregroundStyle(.secondary).frame(width: Extent.touch, height: Extent.touch).contentShape(.rect)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(say("빼기"))
        }
    }

    private func icon(_ file: FileOnDisk) -> Icon { file.type.hasPrefix("video/") ? .film : file.type.hasPrefix("image/") ? .photo : .file }

    private func weight(_ url: URL) -> String? {
        (try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize).map { Int64($0).formatted(.byteCount(style: .file)) }
    }

    // MARK: 보내기

    private var foot: some View {
        HStack(spacing: 12) {
            Text(said ?? "").font(.system(size: 13)).foregroundStyle(sharing.trouble == nil && !sharing.isAlone ? .secondary : .primary).lineLimit(2)
                .frame(maxWidth: .infinity, alignment: .leading)
            Button { Task { await sharing.send() } } label: {
                Group {
                    if sharing.stage == .sending {
                        ProgressView().controlSize(.small).tint(Color(uiColor: .systemBackground))
                    } else {
                        Text(isMemo ? say("담기") : say("보내기")).font(.system(size: 15, weight: .semibold))
                    }
                }
                .frame(minWidth: 52, minHeight: 20)
                .padding(.horizontal, 18)
                .padding(.vertical, 12)
                .foregroundStyle(Color(uiColor: .systemBackground))
                .background(.primary.opacity(sharing.canSend ? 1 : 0.22), in: Capsule())
            }
            .buttonStyle(.plain)
            .disabled(!sharing.canSend)
        }
        .onChange(of: said) { if let said { AccessibilityNotification.Announcement(said).post() } }
    }

    /// 단추 옆의 한마디: 다 됐다는 말이나 안 된 까닭.
    private var said: String? {
        if case .over(let words) = sharing.stage { return words }
        return sharing.trouble ?? (sharing.isAlone ? Delivery.Trouble.alone.line : nil)
    }
}
#endif
