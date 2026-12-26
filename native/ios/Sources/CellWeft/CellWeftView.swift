import SwiftUI

/// Documents stay private to the app. Hosts with accounts or workspaces can
/// supply one subdirectory per account without changing the page schema.
public enum CellWeftStorage: Hashable {
    case local
    case memory
    case directory(URL)
}

/// A native page backed by a single Rust session. Embeddable in a navigation
/// stack or a tab. Changing page identity replaces the session.
@MainActor
public struct CellWeftView: View {
    private let page: String
    private let storage: CellWeftStorage

    public init(page: String, storage: CellWeftStorage = .local) {
        self.page = page
        self.storage = storage
    }

    public var body: some View {
        MountedPage(page: page, storage: storage)
            .id(page).id(storage)
    }
}

@MainActor
private struct MountedPage: View {
    @StateObject private var session: Session
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.verticalSizeClass) private var verticalSize
    @Environment(\.dynamicTypeSize) private var textSize

    init(page: String, storage: CellWeftStorage) {
        _session = StateObject(wrappedValue: Session(page: page, storage: storage))
    }

    var body: some View {
        if let reason = session.failure {
            Text(reason).padding()
        } else if let page = session.page {
            let theme = page.theme
            // Reserve the footer's actual height. Controls behind an inset
            // could otherwise be exposed as tappable to accessibility clients.
            VStack(spacing: 0) {
                content(page)
                footer(page)
            }
            .background(Color(rgb: theme.background).ignoresSafeArea())
            .foregroundStyle(Color(rgb: theme.foreground))
            .buttonStyle(AccentButton(color: Color(rgb: theme.accent)))
            .tint(Color(rgb: theme.accent))
            .sheet(isPresented: Binding(get: { session.presenting }, set: { if !$0 { session.back() } })) {
                DialogSheet(session: session)
                    .tint(Color(rgb: theme.accent))
                    .presentationDetents([.medium, .large])
                    .presentationDragIndicator(.visible)
            }
            .preferredColorScheme(theme.scheme)
            .environmentObject(session)
            .task(id: page.task?.ticket) {
                guard let ticket = page.task?.ticket else { return }
                while session.page?.task?.ticket == ticket && session.failure == nil {
                    do { try await Task.sleep(for: .milliseconds(90)) }
                    catch { return }
                    session.tick(ticket)
                }
            }
        }
    }

    private func content(_ page: Page) -> some View {
        ScrollViewReader { proxy in
            ScrollView {
                VStack(spacing: 15) {
                    masthead(page)
                    if let layout = page.layout {
                        BlockView(layout: layout, page: page)
                    } else {
                        GroupBoxView(title: "设置", theme: page.theme) {
                            ForEach(page.form.nodes) { field in
                                FieldView(field: field, page: page).id(field.id)
                            }
                        }
                    }
                }
                .padding(.horizontal, 18).padding(.bottom, 20)
                .frame(maxWidth: 1100)
            }
            .onChange(of: session.jump) { target in
                guard let target else { return }
                if page.preferences.motion && !reduceMotion {
                    withAnimation { proxy.scrollTo(target, anchor: .center) }
                } else {
                    proxy.scrollTo(target, anchor: .center)
                }
                session.jump = nil
            }
        }
        .frame(maxWidth: .infinity)
    }

    private func masthead(_ page: Page) -> some View {
        let colors = page.theme
        let header = textSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 4))
            : AnyLayout(HStackLayout(spacing: 8))
        return VStack(spacing: 0) {
            header {
                HStack(spacing: 8) {
                    Weave().fill(Color(rgb: colors.accent)).frame(width: 23, height: 23)
                        .accessibilityHidden(true)
                    Text(page.brand).font(.system(.headline, design: .monospaced))
                        .lineLimit(1).minimumScaleFactor(0.6)
                }
                HStack(spacing: 8) {
                    if !textSize.isAccessibilitySize { Spacer(minLength: 0) }
                    Button { session.send("cycle_theme") } label: {
                        Text(colors.name).frame(minWidth: 44, minHeight: 44)
                    }
                    .accessibilityLabel("切换主题").accessibilityValue(colors.name)
                    .accessibilityIdentifier("cw-theme")
                    if textSize.isAccessibilitySize { Spacer(minLength: 0) }
                    icon("magnifyingglass", "查找", "palette")
                    icon("questionmark.circle", "帮助", "help")
                }
            }
            .padding(.vertical, 5)
            Divider().overlay(Color(rgb: colors.line).opacity(0.5))
            HStack(alignment: .center) {
                VStack(alignment: .leading, spacing: 6) {
                    Text(page.title).font(.title.bold()).accessibilityAddTraits(.isHeader)
                    if !page.subtitle.isEmpty {
                        Text(page.subtitle).font(.subheadline).foregroundStyle(Color(rgb: colors.muted))
                    }
                }
                Spacer(minLength: 0)
                if !page.art.isEmpty {
                    ViewThatFits(in: .horizontal) {
                        Text(verbatim: page.art).font(.system(.caption, design: .monospaced)).fixedSize()
                            .foregroundStyle(Color(rgb: colors.accent)).accessibilityHidden(true)
                            .frame(minWidth: 230, alignment: .trailing)
                        Color.clear.frame(width: 0, height: 0)
                    }
                }
            }.padding(.top, 19).padding(.bottom, 3)
        }
    }

    private func icon(_ name: String, _ label: String, _ op: String) -> some View {
        Button { session.send(op) } label: {
            Image(systemName: name).font(.body.weight(.medium))
                .imageScale(textSize.isAccessibilitySize ? .small : .medium)
                .frame(minWidth: 44, minHeight: 44)
        }
        .accessibilityLabel(label).accessibilityIdentifier("cw-\(op)")
    }

    private func footerButton(_ label: String, _ operation: String) -> some View {
        Button { session.send(operation) } label: {
            Text(label).frame(minWidth: 44, minHeight: 44)
        }
        .accessibilityIdentifier("cw-\(operation)")
    }

    private func footer(_ page: Page) -> some View {
        let c = page.theme
        let status = page.notice.error ? c.error : page.dirty ? c.warning : c.positive
        let wide = verticalSize == .compact && textSize <= .xLarge
        let layout = wide ? AnyLayout(HStackLayout(spacing: 14)) : AnyLayout(VStackLayout(spacing: 1))
        return VStack(spacing: 0) {
            Divider().overlay(Color(rgb: c.line))
            if let task = page.task {
                ProgressView(value: Double(task.percent), total: 100).accessibilityLabel(task.name)
            }
            layout {
                HStack {
                    if let task = page.task {
                        Text("\(task.name)  \(task.percent)%")
                        Spacer()
                        footerButton("取消任务", "cancel_task")
                    } else {
                        Text(page.dirty && page.notice.text == "就绪" ? "有修改待保存" : page.notice.text)
                            .foregroundStyle(Color(rgb: status)).accessibilityIdentifier("cw-status")
                        Spacer(minLength: 3)
                        if page.canRetry {
                            footerButton("重试", "retry")
                        } else {
                            footerButton("放弃修改", "discard").disabled(!page.dirty)
                        }
                    }
                }
                .font(.footnote)
                HStack(spacing: 6) {
                    icon("arrow.uturn.backward", "撤销", "undo").disabled(!page.canUndo)
                    icon("arrow.uturn.forward", "重做", "redo").disabled(!page.canRedo)
                    if !wide { Spacer(minLength: 0) }
                    if let title = page.panelTitle {
                        Button { session.send("panel") } label: {
                            ViewThatFits(in: .horizontal) {
                                Text(title).lineLimit(1).fixedSize()
                                Image(systemName: "eye")
                            }.frame(minWidth: 44, minHeight: 44)
                        }
                        .accessibilityLabel(title).accessibilityIdentifier("cw-panel")
                    }
                    Button { session.send("save") } label: {
                        Text(page.dirty ? "保存 •" : "保存").font(.body.bold())
                            .foregroundStyle(Color(rgb: c.background))
                            .frame(minWidth: 75, minHeight: 44)
                            .background(Color(rgb: c.accent), in: Capsule())
                    }
                    .buttonStyle(.plain).accessibilityLabel("保存").accessibilityIdentifier("cw-save")
                }
            }
            .frame(maxWidth: 1064).padding(.horizontal, 18).padding(.bottom, 6)
        }
        .background(Color(rgb: c.background).ignoresSafeArea(edges: .bottom))
    }
}

private struct AccentButton: ButtonStyle {
    @Environment(\.isEnabled) private var enabled
    let color: Color

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .foregroundStyle(color)
            .contentShape(Rectangle())
            .opacity(enabled ? (configuration.isPressed ? 0.68 : 1) : 0.38)
    }
}

private struct Weave: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        let u = rect.width / 16
        for (x, y, w, h): (CGFloat, CGFloat, CGFloat, CGFloat) in
            [(0, 0, 10, 6), (11, 0, 5, 9), (0, 7, 5, 9), (6, 10, 10, 6)] {
            path.addRect(CGRect(x: x*u, y: y*u, width: w*u, height: h*u))
        }
        return path
    }
}
