import html2pdf
import pytest


def test_convert_simple_html():
    pdf = html2pdf.convert("<html><body><p>Hello</p></body></html>")
    assert isinstance(pdf, bytes)
    assert len(pdf) > 100
    assert pdf[:5] == b"%PDF-"


def test_convert_with_style():
    html = """
    <html><head><style>
        p { color: navy; font-size: 14px; }
    </style></head>
    <body><p>Styled text</p></body></html>
    """
    pdf = html2pdf.convert(html)
    assert pdf[:5] == b"%PDF-"


def test_convert_empty_body():
    pdf = html2pdf.convert("<html><body></body></html>")
    assert pdf[:5] == b"%PDF-"


def test_convert_with_font_dirs():
    pdf = html2pdf.convert(
        "<html><body><p>test</p></body></html>",
        font_dirs=["/nonexistent/path"],
    )
    assert pdf[:5] == b"%PDF-"


def test_convert_non_string_raises():
    with pytest.raises(TypeError):
        html2pdf.convert(123)
