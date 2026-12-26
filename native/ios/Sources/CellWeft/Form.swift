import SwiftUI

/// Measure child content at its final width. Each row is only as tall as its
/// tallest child. Resizing never changes view identity or recreates the model.
private struct Tracks: Layout {
    let limit: Int
    let minimum: CGFloat
    private let gap: CGFloat = 14

    private func geometry(_ width: CGFloat, _ subviews: Subviews) -> (CGFloat, [CGPoint], CGFloat) {
        let count = subviews.count
        let tracks = max(1, min(limit, Int((width + gap) / (minimum + gap))))
        let cell = max(0, (width - gap * CGFloat(tracks - 1)) / CGFloat(tracks))
        var offsets: [CGPoint] = []
        var y: CGFloat = 0
        for row in stride(from: 0, to: count, by: tracks) {
            var height: CGFloat = 0
            for column in 0..<min(tracks, count - row) {
                let item = subviews[row + column]
                let size = item.sizeThatFits(ProposedViewSize(width: cell, height: nil))
                height = max(height, size.height)
                offsets.append(CGPoint(x: CGFloat(column) * (cell + gap), y: y))
            }
            y += height + gap
        }
        return (cell, offsets, max(0, y - gap))
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.width.flatMap { $0.isFinite ? $0 : nil } ?? minimum
        return CGSize(width: width, height: geometry(width, subviews).2)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let (cell, offsets, _) = geometry(bounds.width, subviews)
        for (item, offset) in zip(subviews, offsets) {
            item.place(at: CGPoint(x: bounds.minX + offset.x, y: bounds.minY + offset.y),
                       anchor: .topLeading, proposal: ProposedViewSize(width: cell, height: nil))
        }
    }
}

struct BlockView: View {
    let layout: Block
    let page: Page
    @ScaledMetric private var cell: CGFloat = 10

    var body: some View {
        let children = layout.children ?? []
        switch layout.kind {
        case "section":
            GroupBoxView(title: layout.title ?? "", theme: page.theme) {
                ForEach(children.indices, id: \.self) { i in
                    if i != 0 { Divider().overlay(Color(rgb: page.theme.line).opacity(0.5)) }
                    BlockView(layout: children[i], page: page)
                }
            }
        case "grid":
            Tracks(limit: layout.columns ?? 1, minimum: CGFloat(layout.minWidth ?? 34) * max(10, cell)) {
                ForEach(children.indices, id: \.self) { i in
                    BlockView(layout: children[i], page: page)
                }
            }
        case "stack":
            VStack(spacing: 14) {
                ForEach(children.indices, id: \.self) { i in
                    BlockView(layout: children[i], page: page)
                }
            }
        default:
            if let i = layout.index, page.form.nodes.indices.contains(i) {
                let field = page.form.nodes[i]
                FieldView(field: field, page: page).id(field.id)
            }
        }
    }
}

struct GroupBoxView<Content: View>: View {
    let title: String
    let theme: Palette
    @ViewBuilder let content: () -> Content

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 8) {
                Text("//").font(.system(.headline, design: .monospaced)).accessibilityHidden(true)
                Text(title).font(.headline).accessibilityAddTraits(.isHeader)
            }
            .foregroundStyle(Color(rgb: theme.accent)).padding(.top, 9)
            content()
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 16).padding(.vertical, 8)
        .background(Color(rgb: theme.surface), in: RoundedRectangle(cornerRadius: 14))
        .overlay(RoundedRectangle(cornerRadius: 14).stroke(Color(rgb: theme.line).opacity(0.55)))
    }
}

struct FieldView: View {
    let field: Field
    let page: Page
    @EnvironmentObject private var session: Session
    @ScaledMetric private var minSegment: CGFloat = 68
    private var control: Control { field.control }

    var body: some View {
        let c = page.theme
        let modified = page.modified.contains(field.id)
        let caption = Text(field.label + (modified ? " •" : "")).font(.body.weight(.medium))
            .foregroundStyle(Color(rgb: modified ? c.accent : c.foreground))
            .accessibilityHidden(true)
        VStack(alignment: .leading, spacing: 5) {
            if field.presentation == "slider", let min = control.min, let max = control.max,
               min < max, max - min <= 10000, case .number(let value) = control.value {
                NumberSlider(field: field, value: value, minimum: min, maximum: max, caption: caption)
            } else if field.presentation == "segments", let options = control.options,
                      (2...4).contains(options.count) {
                caption
                ViewThatFits(in: .horizontal) {
                    segments(options).frame(minWidth: minSegment * CGFloat(options.count))
                    input
                }
            } else {
                ViewThatFits(in: .horizontal) {
                    HStack {
                        caption.fixedSize()
                        Spacer(minLength: 12)
                        input.fixedSize()
                    }
                    VStack(alignment: .leading, spacing: 0) { caption; input }
                }
            }
            if let error = page.errors[field.id] {
                Text(error).font(.footnote).foregroundStyle(Color(rgb: c.error))
            } else if !field.help.isEmpty || !field.active {
                Text((field.active ? "" : "不可编辑  ") + field.help)
                    .font(.footnote).foregroundStyle(Color(rgb: c.muted))
            }
        }
        .padding(.vertical, 11)
        .frame(maxWidth: .infinity, alignment: .leading)
        .disabled(!field.active)
    }

    private func segments(_ options: [Control.Option]) -> some View {
        let c = page.theme
        return HStack(spacing: 2) {
            ForEach(options, id: \.key) { item in
                let chosen = item.key == control.value?.text
                Button { session.field(field, "set", item.key) } label: {
                    Text(item.label).frame(maxWidth: .infinity, minHeight: 44)
                        .foregroundStyle(Color(rgb: chosen ? c.background : c.foreground))
                        .background(Color(rgb: chosen ? c.accent : c.background),
                                    in: RoundedRectangle(cornerRadius: 8))
                }
                .accessibilityAddTraits(chosen ? .isSelected : [])
                .accessibilityLabel("\(field.label)，\(item.label)")
                .accessibilityIdentifier("cw-\(field.id)-\(item.key)")
            }
        }
        .padding(3).background(Color(rgb: c.background), in: RoundedRectangle(cornerRadius: 10))
    }

    @ViewBuilder private var input: some View {
        switch control.kind {
        case "switch":
            Toggle(field.label, isOn: Binding(get: { control.value?.text == "true" },
                set: { session.field(field, "set", $0) }))
                .labelsHidden().frame(minHeight: 44)
                .accessibilityLabel(field.label).accessibilityIdentifier("cw-\(field.id)")
        case "stepper":
            HStack(spacing: 2) {
                step(-1)
                editButton
                step(1)
            }
        case "button":
            Button { session.field(field) } label: {
                Text(field.display).frame(minWidth: 64, minHeight: 44)
            }
            .buttonStyle(.bordered).disabled(page.task != nil)
            .accessibilityLabel(field.label).accessibilityIdentifier("cw-\(field.id)")
        default:
            editButton
        }
    }

    private var editButton: some View {
        Button { session.field(field) } label: {
            HStack {
                Text(field.display.isEmpty ? "编辑" : field.display).monospacedDigit()
                if control.kind != "stepper" {
                    Image(systemName: control.kind == "choice" ? "chevron.down" : "pencil")
                        .font(.caption)
                }
            }.frame(minWidth: 44, minHeight: 44)
        }
        .accessibilityLabel(field.label).accessibilityValue(field.display)
        .accessibilityIdentifier("cw-\(field.id)")
    }

    private func step(_ delta: Int) -> some View {
        let increase = delta > 0
        let action = increase ? "increase" : "decrease"
        let limit = increase ? control.max : control.min
        return Button { session.field(field, action) } label: {
            Image(systemName: increase ? "plus" : "minus").frame(width: 44, height: 44)
        }
        .disabled(Int(control.value?.text ?? "") == limit)
        .accessibilityLabel((increase ? "增加" : "减少") + field.label)
        .accessibilityIdentifier("cw-\(field.id)-\(action)")
    }
}

private struct NumberSlider<Caption: View>: View {
    let field: Field
    let value, minimum, maximum: Int
    let caption: Caption
    @EnvironmentObject private var session: Session
    @Environment(\.dynamicTypeSize) private var textSize
    @State private var preview: Int?
    @State private var tracking = false

    var body: some View {
        let display = "\(preview ?? value) \(field.control.unit ?? "")"
        let row = textSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 0))
            : AnyLayout(HStackLayout())
        row {
            caption
            if !textSize.isAccessibilitySize { Spacer() }
            Button { session.field(field) } label: {
                Text(display).monospacedDigit().frame(minWidth: 44, minHeight: 44)
            }
            .accessibilityLabel("输入" + field.label).accessibilityValue(display)
            .accessibilityIdentifier("cw-\(field.id)")
        }
        Slider(value: Binding(get: { Double(preview ?? value) }, set: { next in
            if tracking { preview = Int(next.rounded()) }
            else { session.field(field, "set", Int(next.rounded())) }
        }), in: Double(minimum)...Double(maximum), step: 1) { editing in
            tracking = editing
            if !editing, let preview {
                session.field(field, "set", preview)
                self.preview = nil
            }
        }
        .frame(minHeight: 44)
        .accessibilityLabel(field.label).accessibilityValue(display)
        .accessibilityIdentifier("cw-\(field.id)-slider")
    }
}
