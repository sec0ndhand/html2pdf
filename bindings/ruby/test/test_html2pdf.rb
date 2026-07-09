require "minitest/autorun"
require "html2pdf"

class TestHtml2Pdf < Minitest::Test
  def test_convert_simple_html
    pdf = Html2Pdf.convert("<html><body><p>Hello from Ruby</p></body></html>")
    assert_kind_of String, pdf
    assert pdf.bytesize > 100
    assert_equal "%PDF-", pdf.byteslice(0, 5)
  end

  def test_convert_with_styles
    html = '<html><head><style>p { color: red; }</style></head>
      <body><p>Styled</p></body></html>'
    pdf = Html2Pdf.convert(html)
    assert_equal "%PDF-", pdf.byteslice(0, 5)
  end

  def test_convert_with_font_dirs
    pdf = Html2Pdf.convert("<html><body>test</body></html>", font_dirs: ["/nonexistent"])
    assert_equal "%PDF-", pdf.byteslice(0, 5)
  end
end
