using Xunit;

namespace Html2Pdf.Tests
{
    public class Html2PdfTest
    {
        [Fact]
        public void ConvertSimpleHtml()
        {
            var pdf = Html2PdfConverter.Convert("<html><body><p>Hello</p></body></html>");
            Assert.NotNull(pdf);
            Assert.True(pdf.Length > 100);
            Assert.Equal("%PDF-", System.Text.Encoding.ASCII.GetString(pdf, 0, 5));
        }

        [Fact]
        public void ConvertWithStyles()
        {
            var html = @"<html><head><style>p { color: red; }</style></head>
                <body><p>Styled</p></body></html>";
            var pdf = Html2PdfConverter.Convert(html);
            Assert.Equal("%PDF-", System.Text.Encoding.ASCII.GetString(pdf, 0, 5));
        }

        [Fact]
        public void ConvertWithFontDirs()
        {
            var opts = new ConvertOptions { FontDirs = { "/nonexistent" } };
            var pdf = Html2PdfConverter.Convert("<html><body>test</body></html>", opts);
            Assert.Equal("%PDF-", System.Text.Encoding.ASCII.GetString(pdf, 0, 5));
        }

        [Fact]
        public void ConvertWithBasePath()
        {
            var opts = new ConvertOptions { BasePath = "." };
            var pdf = Html2PdfConverter.Convert("<html><body>test</body></html>", opts);
            Assert.Equal("%PDF-", System.Text.Encoding.ASCII.GetString(pdf, 0, 5));
        }

        [Fact]
        public void MergePdfs()
        {
            var pdfA = Html2PdfConverter.Convert("<html><body><p>Doc A</p></body></html>");
            var pdfB = Html2PdfConverter.Convert("<html><body><p>Doc B</p></body></html>");
            var merged = Html2PdfConverter.MergePdfs(new[] { pdfA, pdfB });
            Assert.Equal("%PDF-", System.Text.Encoding.ASCII.GetString(merged, 0, 5));
        }
    }
}
