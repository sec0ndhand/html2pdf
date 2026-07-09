// Package html2pdf provides Go bindings to the html2pdf Rust library by
// dynamically loading the C FFI shared library via purego (no CGo required).
package html2pdf

import (
	"fmt"
	"os"
	"path/filepath"
	"runtime"
	"unsafe"

	"github.com/ebitengine/purego"
)

// Option configures a conversion performed by Convert.
type Option func(*options)

type options struct {
	fontDirs []string
}

// WithFontDir adds a directory to search for fonts referenced by the HTML/CSS
// being converted. It may be passed multiple times.
func WithFontDir(dir string) Option {
	return func(o *options) {
		o.fontDirs = append(o.fontDirs, dir)
	}
}

var (
	fnOptionsNew    func() uintptr
	fnOptionsAddDir func(uintptr, string)
	fnOptionsFree   func(uintptr)
	fnConvert       func(string, uintptr, *uintptr, *uintptr, *uintptr) int32
	fnBufFree       func(uintptr, uintptr)
	fnErrFree       func(uintptr)
)

func init() {
	libName := libFileName()

	// Look for the library next to the binary, then in common paths.
	searchPaths := []string{
		libName,
		filepath.Join("..", "..", "target", "release", libName),
		filepath.Join("..", "..", "target", "debug", libName),
	}

	if exe, err := os.Executable(); err == nil {
		searchPaths = append([]string{filepath.Join(filepath.Dir(exe), libName)}, searchPaths...)
	}

	if envPath := os.Getenv("HTML2PDF_LIB_PATH"); envPath != "" {
		searchPaths = append([]string{filepath.Join(envPath, libName)}, searchPaths...)
	}

	var lib uintptr
	var err error
	for _, p := range searchPaths {
		lib, err = openLibrary(p)
		if err == nil {
			break
		}
	}
	if err != nil {
		panic(fmt.Sprintf("html2pdf: failed to load %s (searched %v): %v", libName, searchPaths, err))
	}

	purego.RegisterLibFunc(&fnOptionsNew, lib, "html2pdf_options_new")
	purego.RegisterLibFunc(&fnOptionsAddDir, lib, "html2pdf_options_add_font_dir")
	purego.RegisterLibFunc(&fnOptionsFree, lib, "html2pdf_options_free")
	purego.RegisterLibFunc(&fnConvert, lib, "html2pdf_convert")
	purego.RegisterLibFunc(&fnBufFree, lib, "html2pdf_buf_free")
	purego.RegisterLibFunc(&fnErrFree, lib, "html2pdf_err_free")
}

func libFileName() string {
	switch runtime.GOOS {
	case "darwin":
		return "libhtml2pdf_c_ffi.dylib"
	case "windows":
		return "html2pdf_c_ffi.dll"
	default:
		return "libhtml2pdf_c_ffi.so"
	}
}

// Convert renders html to PDF bytes using the html2pdf Rust engine.
//
// Go strings passed to the underlying C functions are automatically
// null-terminated and copied into purego-managed memory by
// purego.RegisterLibFunc, so no manual C-string handling is required here.
func Convert(html string, opts ...Option) ([]byte, error) {
	o := &options{}
	for _, opt := range opts {
		opt(o)
	}

	optsPtr := fnOptionsNew()
	if optsPtr == 0 {
		return nil, fmt.Errorf("html2pdf: failed to allocate options")
	}
	defer fnOptionsFree(optsPtr)

	for _, dir := range o.fontDirs {
		fnOptionsAddDir(optsPtr, dir)
	}

	var bufPtr, lenPtr, errPtr uintptr
	rc := fnConvert(html, optsPtr, &bufPtr, &lenPtr, &errPtr)

	if rc != 0 {
		if errPtr != 0 {
			msg := goString(errPtr)
			fnErrFree(errPtr)
			return nil, fmt.Errorf("html2pdf: %s", msg)
		}
		return nil, fmt.Errorf("html2pdf: conversion failed (code %d)", rc)
	}

	length := int(lenPtr)
	var result []byte
	if length > 0 {
		result = make([]byte, length)
		copy(result, unsafe.Slice((*byte)(unsafe.Pointer(bufPtr)), length))
	}
	fnBufFree(bufPtr, lenPtr)

	return result, nil
}

// goString reads a null-terminated C string from ptr into a Go string,
// copying the bytes so the result stays valid after the C memory backing
// ptr is freed.
func goString(ptr uintptr) string {
	if ptr == 0 {
		return ""
	}
	var length int
	for {
		b := *(*byte)(unsafe.Pointer(ptr + uintptr(length)))
		if b == 0 {
			break
		}
		length++
	}
	return string(unsafe.Slice((*byte)(unsafe.Pointer(ptr)), length))
}
