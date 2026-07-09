package html2pdf

import (
	"bytes"
	"testing"
)

func TestConvertSimpleHTML(t *testing.T) {
	pdf, err := Convert("<html><body><p>Hello from Go</p></body></html>")
	if err != nil {
		t.Fatalf("Convert failed: %v", err)
	}
	if len(pdf) < 100 {
		t.Fatalf("PDF too small: %d bytes", len(pdf))
	}
	if !bytes.HasPrefix(pdf, []byte("%PDF-")) {
		t.Fatal("Not a valid PDF")
	}
}

func TestConvertWithFontDirs(t *testing.T) {
	pdf, err := Convert("<html><body>test</body></html>", WithFontDir("/nonexistent"))
	if err != nil {
		t.Fatalf("Convert failed: %v", err)
	}
	if !bytes.HasPrefix(pdf, []byte("%PDF-")) {
		t.Fatal("Not a valid PDF")
	}
}

func TestConvertWithStyles(t *testing.T) {
	html := `<html><head><style>p { color: navy; }</style></head>
		<body><p>Styled from Go</p></body></html>`
	pdf, err := Convert(html)
	if err != nil {
		t.Fatalf("Convert failed: %v", err)
	}
	if !bytes.HasPrefix(pdf, []byte("%PDF-")) {
		t.Fatal("Not a valid PDF")
	}
}

func TestConvertWithBasePath(t *testing.T) {
	pdf, err := Convert("<html><body>test</body></html>", WithBasePath("."))
	if err != nil {
		t.Fatalf("Convert failed: %v", err)
	}
	if !bytes.HasPrefix(pdf, []byte("%PDF-")) {
		t.Fatal("Not a valid PDF")
	}
}

func TestMergePdfs(t *testing.T) {
	pdfA, err := Convert("<html><body><p>Doc A</p></body></html>")
	if err != nil {
		t.Fatalf("Convert failed: %v", err)
	}
	pdfB, err := Convert("<html><body><p>Doc B</p></body></html>")
	if err != nil {
		t.Fatalf("Convert failed: %v", err)
	}

	merged, err := MergePdfs([][]byte{pdfA, pdfB})
	if err != nil {
		t.Fatalf("MergePdfs failed: %v", err)
	}
	if !bytes.HasPrefix(merged, []byte("%PDF-")) {
		t.Fatal("Not a valid PDF")
	}
}

func TestMergePdfsEmptyErrors(t *testing.T) {
	_, err := MergePdfs(nil)
	if err == nil {
		t.Fatal("expected an error when merging zero documents")
	}
}
