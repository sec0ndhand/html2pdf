use std::ffi::CString;
use std::ptr;

// Force the linker to pull in html2pdf-c-ffi's rlib. Without an explicit
// reference to the crate, rustc has no reason to link its object code, and
// the `extern "C"` declarations below would fail with "symbol not found"
// even though `--extern html2pdf_c_ffi=...` is passed on the command line.
extern crate html2pdf_c_ffi as _;

// Link against our own rlib (Rust can call extern "C" functions from
// the same crate in integration tests via the lib target).
extern "C" {
    fn html2pdf_options_new() -> *mut std::ffi::c_void;
    fn html2pdf_options_free(opts: *mut std::ffi::c_void);
    fn html2pdf_convert(
        html: *const i8,
        opts: *const std::ffi::c_void,
        out_buf: *mut *mut u8,
        out_len: *mut usize,
        out_err: *mut *mut i8,
    ) -> i32;
    fn html2pdf_buf_free(buf: *mut u8, len: usize);
    fn html2pdf_err_free(err: *mut i8);
}

#[test]
fn convert_simple_html_returns_pdf() {
    unsafe {
        let opts = html2pdf_options_new();
        assert!(!opts.is_null());

        let html = CString::new(
            "<html><body><p>Hello from C FFI</p></body></html>"
        ).unwrap();

        let mut buf: *mut u8 = ptr::null_mut();
        let mut len: usize = 0;
        let mut err: *mut i8 = ptr::null_mut();

        let rc = html2pdf_convert(
            html.as_ptr(),
            opts,
            &mut buf,
            &mut len,
            &mut err,
        );

        assert_eq!(rc, 0, "convert should succeed");
        assert!(!buf.is_null());
        assert!(len > 100, "PDF should be non-trivial, got {} bytes", len);

        // Check PDF magic bytes
        let slice = std::slice::from_raw_parts(buf, len);
        assert_eq!(&slice[0..5], b"%PDF-");

        html2pdf_buf_free(buf, len);
        html2pdf_options_free(opts);
    }
}

#[test]
fn convert_invalid_html_still_succeeds() {
    // Even malformed HTML should produce some PDF (html5ever is lenient)
    unsafe {
        let opts = html2pdf_options_new();
        let html = CString::new("<not><valid>").unwrap();

        let mut buf: *mut u8 = ptr::null_mut();
        let mut len: usize = 0;
        let mut err: *mut i8 = ptr::null_mut();

        let rc = html2pdf_convert(html.as_ptr(), opts, &mut buf, &mut len, &mut err);

        assert_eq!(rc, 0);
        assert!(!buf.is_null());

        html2pdf_buf_free(buf, len);
        html2pdf_options_free(opts);
    }
}

#[test]
fn null_options_uses_defaults() {
    unsafe {
        let html = CString::new("<html><body>test</body></html>").unwrap();

        let mut buf: *mut u8 = ptr::null_mut();
        let mut len: usize = 0;
        let mut err: *mut i8 = ptr::null_mut();

        let rc = html2pdf_convert(
            html.as_ptr(),
            ptr::null(),
            &mut buf,
            &mut len,
            &mut err,
        );

        assert_eq!(rc, 0);
        html2pdf_buf_free(buf, len);
    }
}
