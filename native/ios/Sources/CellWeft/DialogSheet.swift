import SwiftUI

struct DialogSheet: View {
    @ObservedObject var session: Session
    @FocusState private var editing: Bool

    var body: some View {
        NavigationStack {
            Group {
                if let edit = session.editor { input(edit) }
                else if let dialog = session.page?.dialog { menu(dialog) }
            }
            .navigationTitle(session.editor?.field.label ?? session.page?.dialog?.title ?? "")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(session.editor == nil ? "返回" : "取消") { session.back() }
                        .accessibilityIdentifier("cw-back")
                }
                if session.editor != nil {
                    ToolbarItem(placement: .confirmationAction) {
                        Button("应用") { session.commit() }.accessibilityIdentifier("cw-apply")
                    }
                }
            }
        }
    }

    private func input(_ edit: Editor) -> some View {
        let f = edit.field
        let c = f.control
        let numeric = c.kind == "stepper"
        return Form {
            Section {
                TextField(f.label, text: Binding(get: { session.editor?.draft ?? "" }, set: {
                    session.editor?.draft = $0
                    session.editor?.error = nil
                }))
                .keyboardType(numeric && (c.min ?? 0) >= 0 ? .numberPad : .default)
                .focused($editing)
                .submitLabel(.done).onSubmit { session.commit() }
                .accessibilityIdentifier("cw-editor")
                .onAppear { editing = true }
            } footer: {
                if let error = edit.error {
                    Text(error).foregroundStyle(.red).accessibilityIdentifier("cw-editor-error")
                } else if let min = c.min, let max = c.max {
                    Text("\(min) – \(max) \(c.unit ?? "")")
                } else if let limit = c.limit {
                    Text("最多 \(limit) 个字符")
                }
            }
            if !f.help.isEmpty { Text(f.help).font(.subheadline) }
        }
    }

    private func menu(_ dialog: Dialog) -> some View {
        let palette = dialog.kind == "palette"
        let confirm = dialog.kind == "discard" || dialog.kind == "quit"
        return List {
            if palette {
                TextField("搜索字段或命令", text: Binding(get: { dialog.query }, set: {
                    session.send("filter", ["query": $0])
                }))
                .autocorrectionDisabled().textInputAutocapitalization(.never)
                .accessibilityIdentifier("cw-search")
                if dialog.items.isEmpty { Text("无匹配结果") }
            }
            if dialog.kind == "help" {
                Text("轻点数值或文字进行编辑。查找可定位字段、切换主题和运行命令。\n\n保存前可以撤销、重做或放弃修改。任务运行中可取消，失败后可重试。向下轻扫可关闭弹窗。")
            } else if !dialog.body.isEmpty {
                Text(verbatim: dialog.body).textSelection(.enabled).accessibilityIdentifier("cw-body")
            }
            if palette || confirm || dialog.kind == "choose" {
                ForEach(dialog.items.indices, id: \.self) { i in
                    let item = dialog.items[i]
                    let selected = dialog.kind == "choose" && dialog.index == i
                    Button(role: confirm && i == 1 ? .destructive : nil) {
                        session.send("pick", ["index": i])
                    } label: {
                        HStack {
                            Text(item.label)
                            Spacer()
                            if selected { Image(systemName: "checkmark") }
                            if palette { Text(item.hint).font(.footnote).foregroundStyle(.secondary) }
                        }
                        .frame(minHeight: 44)
                    }
                    .accessibilityAddTraits(selected ? .isSelected : [])
                    .accessibilityIdentifier("cw-pick-\(i)")
                }
            }
        }
    }
}
