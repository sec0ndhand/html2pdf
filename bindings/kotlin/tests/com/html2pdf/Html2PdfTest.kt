package com.html2pdf

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class Html2PdfKtTest {
    @Test
    fun `convert simple HTML to PDF`() {
        val pdf = Html2PdfKt.convert("<html><body><p>Hello from Kotlin</p></body></html>")
        assertTrue(pdf.size > 100)
        assertEquals("%PDF-", String(pdf, 0, 5))
    }

    @Test
    fun `convert with font dirs`() {
        val opts = KConvertOptions(fontDirs = listOf("/nonexistent"))
        val pdf = Html2PdfKt.convert("<html><body>test</body></html>", opts)
        assertEquals("%PDF-", String(pdf, 0, 5))
    }

    @Test
    fun `convert with styles`() {
        val html = """
            <html><head><style>p { color: navy; }</style></head>
            <body><p>Styled from Kotlin</p></body></html>
        """.trimIndent()
        val pdf = Html2PdfKt.convert(html)
        assertEquals("%PDF-", String(pdf, 0, 5))
    }
}
