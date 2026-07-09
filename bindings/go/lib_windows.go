//go:build windows

package html2pdf

import "syscall"

// openLibrary loads the shared library at path and returns a handle usable
// with purego.RegisterLibFunc.
//
// purego.Dlopen is only implemented for Unix-like platforms, so on Windows
// we load the DLL with syscall.LoadLibrary instead (mirrors the approach
// used by purego's own examples/libc/main_windows.go to avoid adding an
// extra dependency on golang.org/x/sys/windows).
func openLibrary(path string) (uintptr, error) {
	h, err := syscall.LoadLibrary(path)
	if err != nil {
		return 0, err
	}
	return uintptr(h), nil
}
