// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "DuiRenderMacOS",
    platforms: [.macOS(.v14)],
    products: [
        .executable(name: "dui-mac-render", targets: ["DuiMacRenderHost"]),
        .executable(name: "dui-coretext-measurer", targets: ["DuiCoreTextMeasurer"]),
    ],
    targets: [
        .target(name: "DuiMacModel"),
        .target(name: "DuiSwiftUIRenderer", dependencies: ["DuiMacModel"]),
        .target(name: "DuiAppKitRenderer", dependencies: ["DuiMacModel"]),
        .executableTarget(
            name: "DuiCoreTextMeasurer",
            dependencies: ["DuiMacModel"]
        ),
        .executableTarget(
            name: "DuiMacRenderHost",
            dependencies: ["DuiMacModel", "DuiSwiftUIRenderer", "DuiAppKitRenderer"]
        ),
        .testTarget(
            name: "DuiSwiftUIRendererTests",
            dependencies: ["DuiMacModel", "DuiSwiftUIRenderer"]
        ),
        .testTarget(
            name: "DuiAppKitRendererTests",
            dependencies: ["DuiMacModel", "DuiAppKitRenderer"]
        ),
    ]
)
