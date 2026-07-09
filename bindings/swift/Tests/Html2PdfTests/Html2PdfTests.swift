import XCTest
@testable import Html2Pdf

final class Html2PdfTests: XCTestCase {
    func testConvertSimpleHtml() throws {
        let pdf = try convert(html: "<html><body><p>Hello from Swift</p></body></html>", fontDirs: [], basePath: nil)
        XCTAssertGreaterThan(pdf.count, 100)
        XCTAssertEqual(String(bytes: Array(pdf.prefix(5)), encoding: .ascii), "%PDF-")
    }

    func testConvertWithStyles() throws {
        let html = """
        <html><head><style>p { color: red; }</style></head>
        <body><p>Styled</p></body></html>
        """
        let pdf = try convert(html: html, fontDirs: [], basePath: nil)
        XCTAssertEqual(String(bytes: Array(pdf.prefix(5)), encoding: .ascii), "%PDF-")
    }

    func testConvertWithFontDirs() throws {
        let pdf = try convert(html: "<html><body>test</body></html>", fontDirs: ["/nonexistent"], basePath: nil)
        XCTAssertEqual(String(bytes: Array(pdf.prefix(5)), encoding: .ascii), "%PDF-")
    }

    func testConvertWithBasePath() throws {
        let pdf = try convert(html: "<html><body>test</body></html>", fontDirs: [], basePath: ".")
        XCTAssertEqual(String(bytes: Array(pdf.prefix(5)), encoding: .ascii), "%PDF-")
    }

    func testMergePdfs() throws {
        let pdfA = try convert(html: "<html><body><p>Doc A</p></body></html>", fontDirs: [], basePath: nil)
        let pdfB = try convert(html: "<html><body><p>Doc B</p></body></html>", fontDirs: [], basePath: nil)
        let merged = try mergePdfs(documents: [pdfA, pdfB])
        XCTAssertEqual(String(bytes: Array(merged.prefix(5)), encoding: .ascii), "%PDF-")
    }
}
