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
