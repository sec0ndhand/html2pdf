import XCTest
@testable import Html2Pdf

final class Html2PdfTests: XCTestCase {
    func testConvertSimpleHtml() throws {
        let pdf = try convert(html: "<html><body><p>Hello from Swift</p></body></html>", fontDirs: [])
        XCTAssertGreaterThan(pdf.count, 100)
        XCTAssertEqual(String(bytes: Array(pdf.prefix(5)), encoding: .ascii), "%PDF-")
    }

    func testConvertWithStyles() throws {
        let html = """
        <html><head><style>p { color: red; }</style></head>
        <body><p>Styled</p></body></html>
        """
        let pdf = try convert(html: html, fontDirs: [])
        XCTAssertEqual(String(bytes: Array(pdf.prefix(5)), encoding: .ascii), "%PDF-")
    }

    func testConvertWithFontDirs() throws {
        let pdf = try convert(html: "<html><body>test</body></html>", fontDirs: ["/nonexistent"])
        XCTAssertEqual(String(bytes: Array(pdf.prefix(5)), encoding: .ascii), "%PDF-")
    }
}
