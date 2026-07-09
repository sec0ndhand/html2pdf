package com.html2pdf;

import static org.junit.jupiter.api.Assertions.*;
import org.junit.jupiter.api.Test;

class Html2PdfTest {
    @Test
    void convertSimpleHtml() throws Html2PdfException {
        byte[] pdf = Html2Pdf.convert("<html><body><p>Hello</p></body></html>");
        assertNotNull(pdf);
        assertTrue(pdf.length > 100);
        assertEquals("%PDF-", new String(pdf, 0, 5));
    }

    @Test
    void convertWithStyles() throws Html2PdfException {
        String html = "<html><head><style>p { color: red; }</style></head>"
            + "<body><p>Styled</p></body></html>";
        byte[] pdf = Html2Pdf.convert(html);
        assertEquals("%PDF-", new String(pdf, 0, 5));
    }

    @Test
    void convertWithFontDirs() throws Html2PdfException {
        ConvertOptions opts = new ConvertOptions().addFontDir("/nonexistent");
        byte[] pdf = Html2Pdf.convert("<html><body>test</body></html>", opts);
        assertEquals("%PDF-", new String(pdf, 0, 5));
    }

    @Test
    void convertWithBasePath() throws Html2PdfException {
        ConvertOptions opts = new ConvertOptions().setBasePath(".");
        byte[] pdf = Html2Pdf.convert("<html><body>test</body></html>", opts);
        assertEquals("%PDF-", new String(pdf, 0, 5));
    }

    @Test
    void mergePdfs() throws Html2PdfException {
        byte[] pdfA = Html2Pdf.convert("<html><body><p>Doc A</p></body></html>");
        byte[] pdfB = Html2Pdf.convert("<html><body><p>Doc B</p></body></html>");
        byte[] merged = Html2Pdf.mergePdfs(new byte[][] { pdfA, pdfB });
        assertNotNull(merged);
        assertEquals("%PDF-", new String(merged, 0, 5));
    }
}
