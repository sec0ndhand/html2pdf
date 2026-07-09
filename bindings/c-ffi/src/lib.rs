use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::catch_unwind;
use std::ptr;

pub struct Html2PdfOptions {
    inner: pdf2html::ConvertOptions,
}

#[no_mangle]
pub extern "C" fn html2pdf_options_new() -> *mut Html2PdfOptions {
    let result = catch_unwind(|| {
        Box::into_raw(Box::new(Html2PdfOptions {
            inner: pdf2html::ConvertOptions::default(),
        }))
    });
    match result {
        Ok(ptr) => ptr,
        Err(_) => ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "C" fn html2pdf_options_add_font_dir(
    opts: *mut Html2PdfOptions,
    path: *const c_char,
) {
    let result = catch_unwind(|| {
        if opts.is_null() || path.is_null() {
            return;
        }
        let path_str = unsafe { CStr::from_ptr(path) }.to_string_lossy();
        unsafe { &mut *opts }
            .inner
            .font_dirs
            .push(std::path::PathBuf::from(path_str.as_ref()));
    });
    let _ = result;
}

#[no_mangle]
pub extern "C" fn html2pdf_options_free(opts: *mut Html2PdfOptions) {
    let _ = catch_unwind(|| {
        if !opts.is_null() {
            unsafe { drop(Box::from_raw(opts)) };
        }
    });
}

#[no_mangle]
pub extern "C" fn html2pdf_convert(
    html: *const c_char,
    opts: *const Html2PdfOptions,
    out_buf: *mut *mut u8,
    out_len: *mut usize,
    out_err: *mut *mut c_char,
) -> i32 {
    let result = catch_unwind(|| {
        if html.is_null() || out_buf.is_null() || out_len.is_null() || out_err.is_null() {
            return -1;
        }

        let html_str = unsafe { CStr::from_ptr(html) }.to_string_lossy();

        let options = if opts.is_null() {
            pdf2html::ConvertOptions::default()
        } else {
            unsafe { &*opts }.inner.clone()
        };

        match pdf2html::convert_html_to_pdf(&html_str, options) {
            Ok(pdf_bytes) => {
                let len = pdf_bytes.len();
                let buf = pdf_bytes.leak().as_mut_ptr();
                unsafe {
                    *out_buf = buf;
                    *out_len = len;
                    *out_err = ptr::null_mut();
                }
                0
            }
            Err(e) => {
                let msg = CString::new(e.to_string()).unwrap_or_default();
                unsafe {
                    *out_buf = ptr::null_mut();
                    *out_len = 0;
                    *out_err = msg.into_raw();
                }
                1
            }
        }
    });

    match result {
        Ok(code) => code,
        Err(_) => {
            // A panic was caught. The caller must never read uninitialized
            // memory through these out-pointers, so write safe defaults
            // before signaling failure, but only if the pointers themselves
            // are valid (mirrors the null checks done in the non-panic path).
            unsafe {
                if !out_buf.is_null() {
                    *out_buf = ptr::null_mut();
                }
                if !out_len.is_null() {
                    *out_len = 0;
                }
                if !out_err.is_null() {
                    *out_err = ptr::null_mut();
                }
            }
            -1
        }
    }
}

#[no_mangle]
pub extern "C" fn html2pdf_buf_free(buf: *mut u8, len: usize) {
    let _ = catch_unwind(|| {
        if !buf.is_null() && len > 0 {
            unsafe { drop(Vec::from_raw_parts(buf, len, len)) };
        }
    });
}

#[no_mangle]
pub extern "C" fn html2pdf_err_free(err: *mut c_char) {
    let _ = catch_unwind(|| {
        if !err.is_null() {
            unsafe { drop(CString::from_raw(err)) };
        }
    });
}
