import SwiftUI

// Decoded snapshots are observations. Only the Rust session changes a field.
struct Page: Decodable {
    let brand: String
    let title: String
    let subtitle: String
    let panelTitle: String?
    let art: String
    let layout: Block?
    let form: FormState
    let dirty: Bool
    let modified: Set<String>
    let errors: [String: String]
    let notice: Notice
    let dialog: Dialog?
    let task: ProgressState?
    let theme: Palette
    let preferences: Preferences
    let canUndo, canRedo, canRetry: Bool
}

struct Preferences: Decodable {
    let motion: Bool
}

struct Block: Decodable {
    let kind: String
    let index: Int?
    let title: String?
    let columns, minWidth: Int?
    let children: [Block]?
}

struct FormState: Decodable {
    let focus: String?
    let nodes: [Field]
}

struct Field: Decodable, Identifiable {
    let id, label, help, display: String
    let presentation: String?
    let readOnly, disabled: Bool
    let control: Control
    var active: Bool { !disabled && !readOnly }
}

struct Control: Decodable {
    struct Option: Decodable {
        let key, label: String
    }

    let kind: String
    let value: Scalar?
    let min, max, limit: Int?
    let unit: String?
    let options: [Option]?
}

enum Scalar: Decodable {
    case number(Int), text(String), flag(Bool)

    init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        if let n = try? container.decode(Int.self) { self = .number(n) }
        else if let b = try? container.decode(Bool.self) { self = .flag(b) }
        else { self = .text(try container.decode(String.self)) }
    }

    var text: String {
        switch self {
        case .number(let n): return String(n)
        case .flag(let b): return String(b)
        case .text(let s): return s
        }
    }
}

struct Notice: Decodable {
    let text: String
    let error: Bool
}

struct ProgressState: Decodable {
    let ticket, percent: Int
    let name: String
}

struct Dialog: Decodable {
    struct Item: Decodable {
        let label, hint: String
    }
    let title, kind, body, query: String
    let index: Int
    let items: [Item]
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
