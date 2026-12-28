import CoreText
import SwiftUI
import UIKit

// The document, pinned footer and animation planes share a single font
// profile. Resolve it once per draw, never once per glyph.
final class GridBaselines {
    private struct Key: Equatable {
        let size, scale: CGFloat
        let locale: Locale
        let weight: LegibilityWeight?
    }

    private var key: Key?
    private var offsets = Offsets(regular: 0, strong: 0)

    struct Offsets {
        let regular, strong: CGFloat

        func shift(for run: Ink) -> CGFloat {
            guard let value = run.text.unicodeScalars.first?.value else { return 0 }
            switch value {
            case 0x2e80...0x2fdf, 0x3000...0x303f, 0x31c0...0x31ef, 0x3400...0x4dbf,
                 0x4e00...0x9fff, 0xf900...0xfaff, 0xfe10...0xfe19, 0xfe30...0xfe6f,
                 0xff01...0xff60, 0x20000...0x2fa1f, 0x30000...0x3347f:
                if run.text.unicodeScalars.contains("\u{fe0f}") { return 0 }
                return run.bold ? strong : regular
            default: return 0
            }
        }
    }

    func resolve(size: CGFloat, in context: GraphicsContext) -> Offsets {
        let env = context.environment
        let next = Key(size: size, scale: env.displayScale, locale: env.locale, weight: env.legibilityWeight)
        if key != next {
            key = next
            offsets = Offsets(regular: measure(next, bold: false, context: context),
                              strong: measure(next, bold: true, context: context))
        }
        return offsets
    }

    static func text(_ string: String, size: CGFloat, bold: Bool) -> Text {
        Text(verbatim: string)
            .font(.system(size: size, weight: bold ? .bold : .regular, design: .monospaced))
    }

    private func measure(_ key: Key, bold: Bool, context: GraphicsContext) -> CGFloat {
        let font = UIFont.monospacedSystemFont(ofSize: key.size, weight: bold ? .bold : .regular)
        let language = NSAttributedString.Key(kCTLanguageAttributeName as String)
        let limit = CGSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        func center(_ sample: String) -> CGFloat? {
            let line = CTLineCreateWithAttributedString(NSAttributedString(
                string: sample, attributes: [.font: font, language: key.locale.identifier]))
            let ink = CTLineGetBoundsWithOptions(line, .useGlyphPathBounds)
            guard !ink.isEmpty, ink.midY.isFinite else { return nil }
            let glyph = context.resolve(Self.text(sample, size: key.size, bold: bold))
            // Core Text's y-axis points up from the baseline. Canvas draws
            // from the center of the resolved line, including fallback leading.
            return glyph.firstBaseline(in: limit) - glyph.measure(in: limit).height / 2 - ink.midY
        }
        guard let a = center("H08"), let b = center("国中"), key.scale > 0 else { return 0 }
        let pixels = ((a - b) * key.scale).rounded()
        let cap = floor(key.size * key.scale / 4)
        return pixels.isFinite ? max(-cap, min(cap, pixels)) / key.scale : 0
    }
}
