<?php

use PHPUnit\Framework\TestCase;

class Html2PdfTest extends TestCase
{
    public function testConvertSimpleHtml(): void
    {
        $pdf = html2pdf_convert('<html><body><p>Hello from PHP</p></body></html>');
        $this->assertIsString($pdf);
        $this->assertGreaterThan(100, strlen($pdf));
        $this->assertStringStartsWith('%PDF-', $pdf);
    }

    public function testConvertWithStyles(): void
    {
        $html = '<html><head><style>p { color: red; }</style></head>
            <body><p>Styled</p></body></html>';
        $pdf = html2pdf_convert($html);
        $this->assertStringStartsWith('%PDF-', $pdf);
    }

    public function testConvertWithFontDirs(): void
    {
        $pdf = html2pdf_convert('<html><body>test</body></html>', ['/nonexistent']);
        $this->assertStringStartsWith('%PDF-', $pdf);
    }
}
