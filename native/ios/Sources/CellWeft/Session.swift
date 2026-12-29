import CellWeftBridge
import Foundation
import SwiftUI

private struct Reply: Decodable {
    struct Screen: Decodable {
        struct Style: Decodable { let textScale: CGFloat? }
        let style: Style?
    }
    let screen: Screen?
    let api: Int
    let handle: Int64?
    let effect: String?
    let error: String?
    let scene: Page?
    let damage: Damage?
    let fade: WindowFade?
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

@MainActor
final class Session: ObservableObject {
    private(set) var textScale: CGFloat = 1
    private var handle: Int64?
    private var metrics: Metrics?
    private var reduced = false
    private var now: UInt64 { UInt64(ProcessInfo.processInfo.systemUptime * 1000) }
    @Published private(set) var page: Page?
    @Published private(set) var failure: String?
    @Published var jump: String?
    var draft = ""
    var composing = false
    var scrollRows: [String: CGFloat] = [:]
    var restoreRow: CGFloat?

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
            guard let id = reply.handle else {
                throw BridgeError("运行库未返回页面")
            }
            handle = id
            textScale = (reply.screen?.style?.textScale ?? 100) / 100
        } catch {
            failure = error.localizedDescription
        }
    }

    deinit {
        if let id = handle {
            Task { @MainActor in _ = try? Bridge.request("close", handle: id) }
        }
    }

    func resize(_ next: Metrics) {
        guard metrics != next else { return }
        metrics = next
        render()
    }

    func send(_ id: String, version: UInt64? = nil, number: Int? = nil) {
        guard let page, version == nil || page.version == version else { return }
        if composing && ["commit", "key:enter", "key:save"].contains(id) { return }
        var event: [String: Any] = ["id": id, "version": page.version]
        if id == "search" || page.scope == "edit" { event["text"] = draft }
        event["number"] = number
        render(event: event)
    }

    func tick(_ ticket: UInt64) {
        guard page?.task?.ticket == ticket else { return }
        render(ticket: ticket)
    }

    func motion(reduced: Bool) {
        guard self.reduced != reduced else { return }
        self.reduced = reduced
        render()
    }

    func animate(_ current: Page) {
        guard current === page, !reduced, let metrics, let handle else { return }
        do {
            let reply = try Bridge.request("animate", handle: handle, [
                "metrics": metrics.arguments, "version": current.version, "now_ms": now
            ])
            guard let damage = reply.damage, damage.version == current.version else {
                render()
                return
            }
            let layers = current.layers ?? []
            for update in damage.layers {
                guard layers.indices.contains(update.id) else {
                    render()
                    return
                }
                layers[update.id].ink = update.ink
            }
            current.fade?.advance(damage.fade)
            current.nextMs = damage.nextMs
        } catch {
            failure = error.localizedDescription
        }
    }

    private func render(event: [String: Any]? = nil, ticket: UInt64? = nil) {
        guard let metrics, let handle else { return }
        do {
            var args: [String: Any] = [
                "metrics": metrics.arguments, "now_ms": now, "reduced": reduced
            ]
            args["event"] = event
            args["ticket"] = ticket
            if let page, page.scope == "main", let position = scrollRows[page.page ?? ""] {
                args["scroll_row"] = max(0, Int(position.rounded()))
            }
            let result = try Bridge.request("frame", handle: handle, args)
            guard let next = result.scene, let effect = result.effect else {
                throw BridgeError("字符界面数据无效")
            }
            let old = page
            let action = event?["id"] as? String ?? ""
            if old?.scope != next.scope {
                draft = next.nodes.first { $0.id == "edit" || $0.id == "search" }?.value ?? ""
                composing = false
            }
            next.fade = result.fade
            page = next
            let invalidField = !action.isEmpty && next.flash == nil && next.statusError == true &&
                old?.notice.serial != next.notice.serial && next.nodes.contains { $0.id == next.focus && $0.invalid }
            if old == nil && next.scope == "splash" {
                jump = "title"
            } else if old != nil && (old?.scope != next.scope || old?.page != next.page || action == "back" || action == "key:back") {
                restoreRow = next.scope == "main" ? scrollRows[next.page ?? ""] : nil
                jump = next.scope == "main" ? (next.focus.isEmpty ? "back" : next.focus) : "title"
            } else if invalidField || action.hasPrefix("nav:") || (["save", "key:save"].contains(action) && next.statusError == true)
                        || ["undo", "redo", "key:undo", "key:redo", "key:up", "key:down"].contains(action)
                        || (next.scope == "edit" && effect == "rejected") {
                jump = next.focus
            }
            if UIAccessibility.isVoiceOverRunning, let old,
               old.notice.serial != next.notice.serial, !next.notice.text.isEmpty {
                UIAccessibility.post(notification: .announcement, argument: next.notice.text)
            }
        } catch {
            failure = error.localizedDescription
        }
    }
}
