import SwiftUI

@MainActor
struct Target: View {
    let session: Session
    let page: Page
    let node: Region
    let grid: GridUnit
    @GestureState private var tracking = false
    // GestureState can reset before the release callback. Preserve the
    // original scene generation and cancellation flag until that callback.
    @State private var drag: TrackContact?
    @State private var hover = false
    @FocusState private var focused: Bool

    private func perform() {
        guard !node.disabled else { return }
        session.send(node.id, version: page.version)
    }

    private var hint: String {
        if node.invalid { return "错误，" + node.help }
        if node.role == "spinbutton" { return "轻点两下输入数值。" + node.help }
        return node.help
    }

    private var area: some View {
        Color.clear.contentShape(Rectangle())
    }

    private var action: some View {
        Button(action: perform) { area }
            .buttonStyle(GridPress(page: page, enabled: !node.disabled, hover: hover, focus: focused))
            .focused($focused)
            .onHover { hover = $0 && !node.disabled }
            .id(grid.metrics)
            .accessibilityLabel(node.label)
            .accessibilityValue(node.expanded.map { $0 ? "已展开" : "已收起" } ?? node.value)
            .accessibilityHint(hint)
            .accessibilityIdentifier(node.id)
            .disabled(node.disabled)
    }

    @ViewBuilder
    private var button: some View {
        switch node.id {
        case "find": action.keyboardShortcut("k")
        case "save": action.keyboardShortcut("s")
        case "undo": action.keyboardShortcut("z")
        case "redo": action.keyboardShortcut("z", modifiers: [.command, .shift])
        case "cancel", "back": action.keyboardShortcut(.cancelAction)
        case "commit" where page.nodes.contains(where: { $0.role == "textarea" }):
            action.keyboardShortcut(.return, modifiers: .command)
        case "commit": action.keyboardShortcut(.defaultAction)
        default: action
        }
    }

    var body: some View {
        ZStack {
            switch node.role {
            case "textarea":
                MultiLineEditor(session: session, region: node, theme: page.theme, font: grid.font)
            case "input", "number":
                CellEditor(session: session, region: node, theme: page.theme, font: grid.font)
            case "label":
                area.onTapGesture(perform: perform).accessibilityHidden(true)
            case "heading", "read", "status":
                let text = area.accessibilityElement(children: .ignore)
                    .accessibilityLabel(node.label)
                    .accessibilityValue(node.value)
                    .accessibilityHint(hint)
                    .accessibilityAddTraits(node.role == "heading" ? [.isHeader, .isStaticText] : .isStaticText)
                    .accessibilityIdentifier(node.id)
                    .disabled(node.disabled)
                if node.role == "heading" {
                    text.accessibilityHeading(AccessibilityHeadingLevel(rawValue: node.level ?? 0) ?? .unspecified)
                } else {
                    text
                }
            case "switch":
                action.accessibilityRepresentation {
                    Toggle(node.label, isOn: Binding(
                        get: { node.checked == true },
                        set: { if $0 != node.checked { perform() } }
                    )).accessibilityIdentifier(node.id).accessibilityHint(hint)
                }
            case "option":
                action.accessibilityAddTraits(node.checked == true ? .isSelected : [])
            case "slider":
                if let values = node.range, values.count == 3 {
                    slider(min: values[0], value: values[1], max: values[2])
                }
            default:
                button
            }
        }
    }

    private func slider(min: Int, value: Int, max: Int) -> some View {
        func set(_ n: Int) {
            if !node.disabled && n != value && (min...max).contains(n) {
                session.send(node.id, version: page.version, number: n)
            }
        }
        func move(to x: CGFloat) {
            let pos = (x / grid.cell - 0.5) / CGFloat(Swift.max(node.w - 1, 1))
            let fraction = Swift.max(0, Swift.min(1, pos))
            set(Int((CGFloat(min) + CGFloat(max - min) * fraction).rounded()))
        }
        let width = CGFloat(node.w) * grid.cell
        let height = CGFloat(node.h) * grid.line
        let version = page.version
        let contact = DragGesture(minimumDistance: 0)
            .updating($tracking) { _, active, _ in active = true }
            .onChanged { event in
                var next = drag ?? TrackContact(version: version)
                if abs(event.translation.height) > 10 &&
                    abs(event.translation.height) > abs(event.translation.width) {
                    next.cancelled = true
                }
                next.x = event.location.x
                drag = next
            }
            .onEnded { event in
                defer { drag = nil }
                guard let drag, drag.version == version, !drag.cancelled,
                      event.location.x >= 0, event.location.x <= width,
                      event.location.y >= 0, event.location.y <= height else { return }
                move(to: event.location.x)
            }
        return area
            .overlay {
                GridFeedback(page: page, hover: hover, focused: focused,
                             pressed: tracking && drag?.version == version && drag?.cancelled == false,
                             position: drag?.x)
            }
            .onHover { hover = $0 && !node.disabled }
            .simultaneousGesture(contact)
            .onChange(of: tracking) { active in
                if !active { drag = nil }
            }
            .id(grid.metrics)
            .disabled(node.disabled)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(node.label)
            .accessibilityValue(node.value)
            .accessibilityHint(hint)
            .accessibilityIdentifier(node.id)
            .accessibilityAdjustableAction { direction in
                switch direction {
                case .increment: set(value + 1)
                case .decrement: set(value - 1)
                @unknown default: break
                }
            }
    }
}

private struct TrackContact {
    let version: UInt64
    var x: CGFloat = 0
    var cancelled = false
}

private struct GridPress: ButtonStyle {
    let page: Page
    let enabled, hover, focus: Bool

    func makeBody(configuration: Configuration) -> some View {
        configuration.label.overlay {
            if enabled {
                GridFeedback(page: page, hover: hover, focused: focus, pressed: configuration.isPressed)
            }
        }
    }
}

/// A local overlay never becomes a separate VoiceOver target and never
/// changes the underlying layout, selection or animation clock.
private struct GridFeedback: View {
    let page: Page
    let hover, focused, pressed: Bool
    var position: CGFloat?

    var body: some View {
        ZStack(alignment: .bottom) {
            if focused {
                Rectangle().strokeBorder(Color(rgb: page.theme.foreground), lineWidth: 1.5)
            }
            if hover || pressed {
                let tint = pressed ? page.pressed : page.hover
                Rectangle().fill(tint.opacity(pressed ? 0.17 : 0.10))
                Rectangle().fill(tint).frame(height: pressed ? 4 : 2)
                if pressed {
                    Rectangle().strokeBorder(tint, lineWidth: 2)
                    if let x = position {
                        GeometryReader { bounds in
                            Rectangle().fill(tint).frame(width: 2)
                                .offset(x: min(max(0, x - 1), bounds.size.width - 2))
                        }
                    }
                }
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}
