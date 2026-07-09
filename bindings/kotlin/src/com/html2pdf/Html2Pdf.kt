package com.html2pdf

data class KConvertOptions(
    val fontDirs: List<String> = emptyList(),
    val basePath: String? = null
)

object Html2PdfKt {
    fun convert(html: String, options: KConvertOptions = KConvertOptions()): ByteArray {
        val javaOpts = ConvertOptions()
        options.fontDirs.forEach { javaOpts.addFontDir(it) }
        options.basePath?.let { javaOpts.setBasePath(it) }
        return Html2Pdf.convert(html, javaOpts)
    }

    fun mergePdfs(documents: List<ByteArray>): ByteArray {
        return Html2Pdf.mergePdfs(documents.toTypedArray())
    }
}
