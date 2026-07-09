package com.html2pdf

data class KConvertOptions(
    val fontDirs: List<String> = emptyList()
)

object Html2PdfKt {
    fun convert(html: String, options: KConvertOptions = KConvertOptions()): ByteArray {
        val javaOpts = ConvertOptions()
        options.fontDirs.forEach { javaOpts.addFontDir(it) }
        return Html2Pdf.convert(html, javaOpts)
    }
}
