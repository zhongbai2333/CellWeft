import SwiftUI
import CellWeft

@main
struct CellWeftDemo: App {
    private var storage: CellWeftStorage {
        let process = ProcessInfo.processInfo
        #if targetEnvironment(simulator)
        if let id = process.environment["CELLWEFT_TEST_WORKSPACE"].flatMap(UUID.init(uuidString:)) {
            return .directory(FileManager.default.temporaryDirectory.appendingPathComponent(id.uuidString))
        }
        #endif
        return process.arguments.contains("--memory") ? .memory : .local
    }

    var body: some Scene {
        WindowGroup {
            let args = ProcessInfo.processInfo.arguments
            let selected = args.firstIndex(of: "--page").flatMap { index in
                args.indices.contains(index + 1) ? args[index + 1] : nil
            }
            CellWeftView(page: selected ?? "gallery", storage: storage)
        }
    }
}
