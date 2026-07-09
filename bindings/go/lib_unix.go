//go:build darwin || freebsd || linux

package html2pdf

import "github.com/ebitengine/purego"

// openLibrary loads the shared library at path and returns a handle usable
// with purego.RegisterLibFunc.
func openLibrary(path string) (uintptr, error) {
	return purego.Dlopen(path, purego.RTLD_NOW|purego.RTLD_GLOBAL)
}
