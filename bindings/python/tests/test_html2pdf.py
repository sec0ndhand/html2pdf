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


def test_convert_with_base_path():
    pdf = html2pdf.convert(
        "<html><body><p>test</p></body></html>",
        base_path=".",
    )
    assert pdf[:5] == b"%PDF-"


def test_merge_pdfs():
    pdf_a = html2pdf.convert("<html><body><p>Doc A</p></body></html>")
    pdf_b = html2pdf.convert("<html><body><p>Doc B</p></body></html>")
    merged = html2pdf.merge_pdfs([pdf_a, pdf_b])
    assert isinstance(merged, bytes)
    assert merged[:5] == b"%PDF-"


def test_merge_pdfs_empty_raises():
    with pytest.raises(RuntimeError):
        html2pdf.merge_pdfs([])
