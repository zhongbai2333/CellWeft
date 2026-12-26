// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "CellWeft",
    platforms: [.iOS(.v16)],
    products: [.library(name: "CellWeft", targets: ["CellWeft"])],
    targets: [
        .binaryTarget(name: "CellWeftBridge", path: "Generated/CellWeftBridge.xcframework"),
        .target(name: "CellWeft", dependencies: ["CellWeftBridge"])
    ]
)
