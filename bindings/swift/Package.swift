// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Html2Pdf",
    products: [
        .library(name: "Html2Pdf", targets: ["Html2Pdf"]),
    ],
    targets: [
        .binaryTarget(
            name: "Html2PdfFFI",
            path: "Html2PdfFFI.xcframework"
        ),
        .target(
            name: "Html2Pdf",
            dependencies: ["Html2PdfFFI"]
        ),
        .testTarget(
            name: "Html2PdfTests",
            dependencies: ["Html2Pdf"]
        ),
    ]
)
