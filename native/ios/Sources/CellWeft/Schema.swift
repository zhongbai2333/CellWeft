import SwiftUI

/// All hosts consume the same integer cell positions, ordered paint operations
/// and semantic targets. A glyph's measured width never moves its neighbours.
final class Page: Decodable {
    let version: UInt64
    let cols, rows, footer: Int
    let scope, title, focus: String
    let page: String?
    let canBack: Bool?
    let theme: Palette
    let feedback: [Int]?
    var hover: Color { Color(rgb: feedback?.first ?? theme.accent) }
    var pressed: Color { Color(rgb: feedback?.last ?? theme.warning) }
    let notice: Notice
    let statusError: Bool?
    let flash: Flash?
    let task: ProgressState?
    let layers: [PaintLayer]?
    var nextMs: Int?
    var fade: WindowFade?
    let ink: [Ink]
    let nodes: [Region]
}

struct Damage: Decodable {
    let version: UInt64
    let nextMs: Int?
    let layers: [PaintLayer]
    let fade: FadeFrame?
}

struct FadeFrame: Decodable {
    let outgoing: Bool
    let progress, shade: Double
}

/// One visible viewport. The bridge only sends the small alpha update on ticks.
final class WindowFade: Decodable, ObservableObject {
    struct Panel: Decodable, Cells { let x, y, w, h: Int }
    let panel: Panel?
    private(set) var ink: [Ink]
    @Published private(set) var frame: FadeFrame?

    private enum CodingKeys: CodingKey { case panel, ink, frame }
    init(from decoder: Decoder) throws {
        let data = try decoder.container(keyedBy: CodingKeys.self)
        panel = try data.decodeIfPresent(Panel.self, forKey: .panel)
        ink = try data.decode([Ink].self, forKey: .ink)
        frame = try data.decode(FadeFrame.self, forKey: .frame)
    }
    func advance(_ next: FadeFrame?) {
        if next == nil || (panel == nil && next?.outgoing == false) { ink.removeAll() }
        frame = next
    }
}

/// A tick invalidates just the corresponding canvas. Regions, focus and
/// the platform editor stay mounted on the same page.
final class PaintLayer: Decodable, ObservableObject, Cells, Identifiable {
    let id, x, y, w, h: Int
    @Published var ink: [Ink]

    private enum CodingKeys: CodingKey { case id, x, y, w, h, ink }

    init(from decoder: Decoder) throws {
        let data = try decoder.container(keyedBy: CodingKeys.self)
        id = try data.decode(Int.self, forKey: .id)
        x = try data.decode(Int.self, forKey: .x)
        y = try data.decode(Int.self, forKey: .y)
        w = try data.decode(Int.self, forKey: .w)
        h = try data.decode(Int.self, forKey: .h)
        ink = try data.decode([Ink].self, forKey: .ink)
    }
}

struct Notice: Decodable {
    let serial: UInt32
    let text: String
    let error: Bool
}

struct ProgressState: Decodable {
    let ticket: UInt64
}

protocol Cells {
    var x: Int { get }
    var y: Int { get }
    var w: Int { get }
    var h: Int { get }
}

struct Flash: Decodable, Cells {
    let serial: UInt32
    let x, y, w, h, remainingMs: Int
    let ink: [Ink]
}

struct Ink: Decodable, Cells {
    let x, y, w, h, color: Int
    let text: String
    let bold: Bool
    let strokes: [[Int]]?
}

struct Region: Decodable, Cells, Identifiable {
    let x, y, w, h: Int
    let id, role, label, value, help: String
    let level: UInt?
    let checked: Bool?
    let expanded: Bool?
    let disabled, invalid: Bool
    let range: [Int]?
}

struct Metrics: Hashable {
    let cols, rows, minW, minH: Int

    var arguments: [String: Int] {
        ["cols": cols, "rows": rows, "min_w": minW, "min_h": minH]
    }
}

struct GridUnit {
    let metrics: Metrics
    let cell, line, font: CGFloat

    init(size: CGSize, scale: CGFloat, font: CGFloat) {
        let unit = min(max(8, ceil(font * 0.56 * scale) / scale), floor(size.width * scale / 12) / scale)
        let column = max(1, unit)
        // Use one comfortable row when a large font is close to 48pt.
        let natural = max(24, ceil(font * 1.5 * scale) / scale)
        let row = natural >= 40 ? max(48, natural) : natural
        self.cell = column
        self.line = row
        self.font = font
        metrics = Metrics(cols: min(Int(UInt16.max), max(12, Int(size.width / column))),
                          rows: min(Int(UInt16.max), max(6, Int(size.height / row))),
                          minW: min(6, Int(ceil(48 / column))), minH: Int(ceil(48 / row)))
    }

    func rect(_ item: some Cells) -> CGRect {
        CGRect(x: CGFloat(item.x) * cell, y: CGFloat(item.y) * line,
               width: CGFloat(item.w) * cell, height: CGFloat(item.h) * line)
    }
}

struct Palette: Decodable {
    let name: String
    let background, surface, line, foreground, muted, accent, error, positive, warning: Int

    var scheme: ColorScheme {
        let luma = ((background >> 16) & 255) * 299
            + ((background >> 8) & 255) * 587 + (background & 255) * 114
        return luma > 128000 ? .light : .dark
    }
}

extension Color {
    init(rgb: Int) {
        self.init(.sRGB, red: Double((rgb >> 16) & 255) / 255,
                  green: Double((rgb >> 8) & 255) / 255, blue: Double(rgb & 255) / 255)
    }
}
