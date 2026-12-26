import CellWeftBridge
import Foundation
import SwiftUI

private struct Reply: Decodable {
    let api: Int
    let handle: Int64?
    let effect: String?
    let error: String?
    let screen: Page?
}

private struct BridgeError: LocalizedError {
    let message: String
    init(_ message: String) { self.message = message }
    var errorDescription: String? { message }
}

@MainActor
private enum Bridge {
    static func request(_ op: String, handle: Int64? = nil, _ data: [String: Any] = [:]) throws -> Reply {
        var request = data
        request["api"] = 1
        request["op"] = op
        request["handle"] = handle
        let encoded = try JSONSerialization.data(withJSONObject: request)
        let text = String(decoding: encoded, as: UTF8.self)
        guard let output = text.withCString({ cellweft_exchange($0) }) else {
            throw BridgeError("无法连接 CellWeft 运行库")
        }
        defer { cellweft_free(output) }
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        let bytes = Data(bytes: output, count: strlen(output))
        let reply = try decoder.decode(Reply.self, from: bytes)
        guard reply.api == 1 else { throw BridgeError("运行库版本不匹配") }
        if let error = reply.error { throw BridgeError(error) }
        return reply
    }
}

struct Editor {
    let field: Field
    var draft: String
    var error: String?
}

@MainActor
final class Session: ObservableObject {
    private var handle: Int64?
    @Published private(set) var page: Page?
    @Published private(set) var failure: String?
    @Published var editor: Editor?
    @Published var jump: String?
    var presenting: Bool { editor != nil || page?.dialog != nil }

    init(page name: String, storage: CellWeftStorage) {
        do {
            var args: [String: Any] = ["app": name]
            switch storage {
            case .memory:
                break
            case .directory(let url):
                guard url.isFileURL else { throw BridgeError("请选择本地文件目录") }
                args["directory"] = url.path
            case .local:
                let base = try FileManager.default.url(for: .applicationSupportDirectory,
                    in: .userDomainMask, appropriateFor: nil, create: true)
                args["directory"] = base.appendingPathComponent("CellWeft", isDirectory: true).path
            }
            let reply = try Bridge.request("open", args)
            guard let id = reply.handle, let screen = reply.screen else {
                throw BridgeError("运行库未返回页面")
            }
            handle = id
            page = screen
        } catch {
            failure = error.localizedDescription
        }
    }

    deinit {
        if let id = handle {
            Task { @MainActor in _ = try? Bridge.request("close", handle: id) }
        }
    }

    private func update(_ op: String, _ args: [String: Any]) -> String {
        do {
            let reply = try Bridge.request(op, handle: handle, args)
            guard let next = reply.screen, let effect = reply.effect else {
                throw BridgeError("界面快照无效")
            }
            page = next
            if effect == "edit", let f = next.form.nodes.first(where: { $0.id == next.form.focus }) {
                editor = Editor(field: f, draft: f.control.value?.text ?? "")
            }
            return effect
        } catch {
            failure = error.localizedDescription
            return "rejected"
        }
    }

    @discardableResult
    func send(_ op: String, _ data: [String: Any] = [:]) -> String {
        let palette = op == "pick" && page?.dialog?.kind == "palette"
        var intent = data
        intent["op"] = op
        let effect = update("send", ["intent": intent])
        if let page, page.dialog == nil,
           palette || op == "undo" || op == "redo" || (op == "save" && !page.errors.isEmpty) {
            jump = page.form.focus
        }
        return effect
    }

    @discardableResult
    func field(_ f: Field, _ type: String = "activate", _ value: Any? = nil) -> String {
        var action: [String: Any] = ["type": type]
        action["value"] = value
        return send("field", ["id": f.id, "action": action])
    }

    func tick(_ ticket: Int) {
        guard page?.task?.ticket == ticket else { return }
        _ = update("tick", ["ticket": ticket])
    }

    func back() {
        if editor != nil { editor = nil }
        else if page?.dialog != nil { send("back") }
    }

    func commit() {
        guard let edit = editor else { return }
        let value: Any
        if edit.field.control.kind == "stepper" {
            guard let n = Int32(edit.draft.trimmingCharacters(in: .whitespaces)) else {
                editor?.error = "请输入整数"
                return
            }
            value = n
        } else {
            value = edit.draft
        }
        if field(edit.field, "set", value) == "rejected" {
            editor?.error = page?.notice.text ?? "输入无效"
        } else {
            editor = nil
        }
    }
}
