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
    @Environment(\.scenePhase) private var phase
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.displayScale) private var scale
    @ScaledMetric(relativeTo: .body) private var font: CGFloat = 16

    init(page: String, storage: CellWeftStorage) {
        _session = StateObject(wrappedValue: Session(page: page, storage: storage))
    }

    var body: some View {
        GeometryReader { proxy in
            let grid = GridUnit(size: proxy.size, scale: scale, font: font * session.textScale)
            ZStack(alignment: .top) {
                Color(rgb: session.page?.theme.background ?? 0).ignoresSafeArea()
                if let reason = session.failure {
                    Text(reason).font(.system(.body, design: .monospaced)).foregroundStyle(.white).padding()
                } else if let page = session.page {
                    Document(session: session, page: page, grid: grid)
                        .id((page.page ?? "") + "/" + page.scope)
                }
            }
            .task(id: grid.metrics) {
                if proxy.size.width > 0 && proxy.size.height > 0 {
                    session.resize(grid.metrics)
                }
            }
        }
        .preferredColorScheme(session.page?.theme.scheme)
        .task(id: session.page?.task?.ticket) {
            guard let ticket = session.page?.task?.ticket else { return }
            while session.page?.task?.ticket == ticket && session.failure == nil {
                do { try await Task.sleep(for: .milliseconds(95)) } catch { return }
                session.tick(ticket)
            }
        }
        .task(id: reduceMotion) { session.motion(reduced: reduceMotion) }
        .task(id: phase == .active && !reduceMotion ? session.page.map(ObjectIdentifier.init) : nil) {
            guard phase == .active, !reduceMotion, let page = session.page else { return }
            while session.page === page, session.failure == nil, let due = page.nextMs {
                do { try await Task.sleep(for: .milliseconds(max(17, due))) } catch { return }
                guard !Task.isCancelled else { return }
                session.animate(page)
            }
        }
    }
}

/// Leave the foreground panel mounted in its final, fully interactive bounds.
/// Only the old page intercepts physical touches. VoiceOver sees the new page.
private struct TransitionInk: View {
    @ObservedObject var fade: WindowFade
    let grid: GridUnit
    let background: Color
    let baselines: GridBaselines

    var body: some View {
        if let frame = fade.frame {
            ZStack(alignment: .topLeading) {
                background
                if frame.outgoing || fade.panel != nil {
                    Glyphs(ink: fade.ink, grid: grid, rows: 0..<grid.metrics.rows,
                           left: 0, baselines: baselines)
                }
                if frame.outgoing { background.opacity(frame.shade) }
            }
            .frame(width: CGFloat(grid.metrics.cols) * grid.cell)
            .mask {
                GeometryReader { view in
                    Path { path in
                        path.addRect(CGRect(origin: .zero, size: view.size))
                        if let panel = fade.panel { path.addRect(grid.rect(panel)) }
                    }.fill(style: FillStyle(eoFill: true))
                }
            }
            .compositingGroup()
            .opacity(fade.panel != nil ? 1 - frame.progress : (frame.outgoing ? 1 : frame.shade))
            .contentShape(Rectangle())
            .onTapGesture {}
            .allowsHitTesting(frame.outgoing)
            .accessibilityHidden(true)
        }
    }
}

private struct BodyPosition: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = nextValue() }
}

@MainActor
private struct Document: View {
    @State private var baselines = GridBaselines()
    @ObservedObject var session: Session
    let page: Page
    let grid: GridUnit
    @AccessibilityFocusState private var voiceFocus: String?
    @State private var expired: UInt32?

    private func band(_ rows: Range<Int>) -> some View {
        let nodes = page.nodes.filter { rows.contains($0.y) }
        return GridRegions(grid: grid, cols: page.cols, rows: rows, nodes: nodes) {
            // Keep each column together even when SwiftUI's geometric order
            // would interleave the rows. Stable IDs also survive reflow.
            ForEach(Array(nodes.enumerated()), id: \.element.id) { index, region in
                Target(session: session, page: page, node: region, grid: grid)
                    .accessibilitySortPriority(Double(nodes.count - index))
                    .accessibilityFocused($voiceFocus, equals: region.id)
                    .id(region.id)
            }
        }
        .background(alignment: .topLeading) {
            ZStack(alignment: .topLeading) {
                Glyphs(ink: page.ink, grid: grid, rows: rows, left: 0, baselines: baselines)
                ForEach(page.layers ?? []) { layer in
                    if rows.contains(layer.y) {
                        Overlay(layer: layer, grid: grid, first: rows.lowerBound, baselines: baselines)
                    }
                }
            }
            .frame(width: CGFloat(page.cols) * grid.cell, height: CGFloat(rows.count) * grid.line,
                   alignment: .topLeading)
            .accessibilityHidden(true)
            .allowsHitTesting(false)
        }
        .environment(\.layoutDirection, .leftToRight)
    }

    var body: some View {
        ScrollViewReader { proxy in
            let end = page.rows - page.footer
            VStack(spacing: 0) {
                ScrollView(.vertical) {
                    band(0..<end)
                        .background {
                            if page.scope == "main" {
                                GeometryReader { geometry in
                                    Color.clear.preference(key: BodyPosition.self,
                                        value: -geometry.frame(in: .named("cw-scroll")).minY / grid.line)
                                }
                            }
                        }
                }
                .coordinateSpace(name: "cw-scroll")
                .onPreferenceChange(BodyPosition.self) { row in
                    if page.scope == "main" && session.page === page {
                        session.scrollRows[page.page ?? ""] = max(0, row)
                    }
                }
                if page.footer > 0 { band(end..<page.rows).fixedSize() }
            }
            .overlay(alignment: .top) {
                if let fade = page.fade {
                    TransitionInk(fade: fade, grid: grid, background: Color(rgb: page.theme.background),
                                  baselines: baselines)
                }
                if let flash = page.flash, expired != flash.serial {
                    let rect = grid.rect(flash)
                    Glyphs(ink: flash.ink, grid: grid, rows: 0..<flash.h, left: 0, baselines: baselines)
                        .frame(width: rect.width, height: rect.height)
                        .offset(x: rect.midX - CGFloat(page.cols) * grid.cell / 2, y: rect.minY)
                        .allowsHitTesting(false)
                        .accessibilityHidden(true)
                }
            }
            .task(id: page.flash?.serial) {
                guard let flash = page.flash, flash.remainingMs > 0 else { return }
                do { try await Task.sleep(for: .milliseconds(flash.remainingMs)) } catch { return }
                if !Task.isCancelled { expired = flash.serial }
            }
            .scrollDismissesKeyboard(.interactively)
            .accessibilityAction(.escape) {
                if page.scope != "main" || page.canBack == true { session.send("key:back") }
            }
            .task(id: session.jump) {
                guard let id = session.jump else { return }
                await Task.yield()
                guard !Task.isCancelled, session.jump == id else { return }
                var anchor: UnitPoint = id == "title" ? .top : .center
                if let offset = session.restoreRow, let node = page.nodes.first(where: { $0.id == id }) {
                    let room = max(1, grid.metrics.rows - page.footer - node.h)
                    let position = (CGFloat(node.y) - offset) / CGFloat(room)
                    anchor = UnitPoint(x: 0.5, y: min(1, max(0, position)))
                }
                session.restoreRow = nil
                proxy.scrollTo(id, anchor: anchor)
                if UIAccessibility.isVoiceOverRunning {
                    voiceFocus = page.scope == "edit" ? "edit" : page.scope == "palette" ? "search" : id
                }
                session.jump = nil
            }
        }
    }
}

/// Place the hit regions with a real layout so ScrollViewReader, focus and
/// accessibility observe the same frames as the Canvas.
private struct GridRegions: Layout {
    let grid: GridUnit
    let cols: Int
    let rows: Range<Int>
    let nodes: [Region]

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        CGSize(width: CGFloat(cols) * grid.cell, height: CGFloat(rows.count) * grid.line)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (view, node) in zip(subviews, nodes) {
            let rect = grid.rect(node).offsetBy(dx: 0, dy: -CGFloat(rows.lowerBound) * grid.line)
            view.place(at: CGPoint(x: bounds.minX + rect.minX, y: bounds.minY + rect.minY),
                       anchor: .topLeading, proposal: ProposedViewSize(rect.size))
        }
    }
}

private struct Overlay: View {
    @ObservedObject var layer: PaintLayer
    let grid: GridUnit
    let first: Int
    let baselines: GridBaselines

    var body: some View {
        let rect = grid.rect(layer)
        Glyphs(ink: layer.ink, grid: grid, rows: layer.y..<(layer.y + layer.h),
               left: layer.x, baselines: baselines)
            .frame(width: rect.width, height: rect.height)
            .offset(x: rect.minX, y: rect.minY - CGFloat(first) * grid.line)
    }
}

private struct Glyphs: View {
    let ink: [Ink]
    let grid: GridUnit
    let rows: Range<Int>
    let left: Int
    let baselines: GridBaselines

    var body: some View {
        Canvas { context, _ in
            let offsets = baselines.resolve(size: grid.font, in: context)
            context.translateBy(x: -CGFloat(left) * grid.cell, y: -CGFloat(rows.lowerBound) * grid.line)
            for run in ink where rows.contains(run.y) {
                let rect = grid.rect(run)
                let color = Color(rgb: run.color)
                if run.text.isEmpty {
                    context.fill(Path(rect), with: .color(color))
                } else if let value = run.text.unicodeScalars.first?.value,
                          (0x2580...0x2590).contains(value), run.text.utf8.count == 3 {
                    var fill = rect
                    switch value {
                    case 0x2580: fill.size.height /= 2
                    case 0x2581...0x2588:
                        fill.size.height *= CGFloat(value - 0x2580) / 8
                        fill.origin.y = rect.maxY - fill.height
                    case 0x2590:
                        fill.origin.x = rect.midX
                        fill.size.width /= 2
                    default: fill.size.width *= CGFloat(0x2590 - value) / 8
                    }
                    context.fill(Path(fill), with: .color(color), style: FillStyle(antialiased: false))
                } else if run.text.hasPrefix("■") || run.text.hasPrefix("▪") {
                    let filled = run.text.hasPrefix("■")
                    let w = grid.cell * (filled ? 0.76 : 0.42)
                    let h = filled ? min(rect.height * 0.55, grid.cell * 1.4) : w
                    var blocks = Path()
                    for j in 0..<run.w {
                        let x = rect.minX + (CGFloat(j) + 0.5) * grid.cell
                        blocks.addRect(CGRect(x: x - w / 2, y: rect.midY - h / 2, width: w, height: h))
                    }
                    context.fill(blocks, with: .color(color))
                } else if run.text == "◉" || run.text == "○" {
                    func ring(_ radius: CGFloat) -> Path {
                        let d = grid.cell * radius
                        return Path(ellipseIn: CGRect(x: rect.midX - d, y: rect.midY - d, width: 2*d, height: 2*d))
                    }
                    context.stroke(ring(0.41), with: .color(color), lineWidth: max(1, grid.cell * 0.12))
                    if run.text == "◉" { context.fill(ring(0.21), with: .color(color)) }
                } else if run.text == "◆" {
                    var diamond = Path()
                    diamond.move(to: CGPoint(x: rect.midX, y: rect.midY - grid.cell * 0.7))
                    diamond.addLine(to: CGPoint(x: rect.maxX, y: rect.midY))
                    diamond.addLine(to: CGPoint(x: rect.midX, y: rect.midY + grid.cell * 0.7))
                    diamond.addLine(to: CGPoint(x: rect.minX, y: rect.midY))
                    diamond.closeSubpath()
                    context.fill(diamond, with: .color(color))
                } else if let strokes = run.strokes {
                    func point(_ x: Int, _ y: Int) -> CGPoint {
                        CGPoint(x: rect.minX + rect.width * CGFloat(x) / 12,
                                y: rect.minY + rect.height * CGFloat(y) / 12)
                    }
                    var path = Path()
                    for segment in strokes where segment.count == 4 {
                        path.move(to: point(segment[0], segment[1]))
                        path.addLine(to: point(segment[2], segment[3]))
                    }
                    let width = max(1, grid.font / 16) * (run.text.hasPrefix("━") ? 2 : 1)
                    context.stroke(path, with: .color(color),
                                   style: StrokeStyle(lineWidth: width, lineCap: .square))
                } else {
                    let text = GridBaselines.text(run.text, size: grid.font, bold: run.bold)
                        .foregroundColor(color)
                    let glyph = context.resolve(text)
                    let width = glyph.measure(in: CGSize(width: CGFloat.greatestFiniteMagnitude,
                                                         height: rect.height)).width
                    var line = context
                    let dy = offsets.shift(for: run)
                    line.translateBy(x: rect.midX, y: rect.midY + dy)
                    if width > rect.width { line.scaleBy(x: rect.width / width, y: 1) }
                    line.draw(glyph, at: .zero, anchor: .center)
                }
            }
        }
    }
}
