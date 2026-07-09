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

/// # Safety
/// `opts` must be a valid pointer from `html2pdf_options_new` (or null).
/// `path` must be a valid null-terminated C string (or null).
#[no_mangle]
pub unsafe extern "C" fn html2pdf_options_add_font_dir(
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

/// # Safety
/// `opts` must be a valid pointer from `html2pdf_options_new` (or null).
/// `path` must be a null-terminated C string (or null).
#[no_mangle]
pub unsafe extern "C" fn html2pdf_options_set_base_path(
    opts: *mut Html2PdfOptions,
    path: *const c_char,
) {
    let _ = catch_unwind(|| {
        if opts.is_null() || path.is_null() {
            return;
        }
        let path_str = unsafe { CStr::from_ptr(path) }.to_string_lossy();
        unsafe { &mut *opts }.inner.base_path = Some(std::path::PathBuf::from(path_str.as_ref()));
    });
}

/// # Safety
/// `opts` must be a valid pointer from `html2pdf_options_new` (or null).
/// After this call, the pointer is invalid and must not be reused.
#[no_mangle]
pub unsafe extern "C" fn html2pdf_options_free(opts: *mut Html2PdfOptions) {
    let _ = catch_unwind(|| {
        if !opts.is_null() {
            unsafe { drop(Box::from_raw(opts)) };
        }
    });
}

/// # Safety
/// `html` must be a valid null-terminated C string.
/// `opts` may be null (defaults are used) or a valid pointer from `html2pdf_options_new`.
/// `out_buf`, `out_len`, and `out_err` must be valid, non-null, writable pointers.
#[no_mangle]
pub unsafe extern "C" fn html2pdf_convert(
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
                let boxed = pdf_bytes.into_boxed_slice();
                let len = boxed.len();
                let buf = Box::into_raw(boxed) as *mut u8;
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

/// # Safety
/// `buf` must be a pointer previously returned via `out_buf` from `html2pdf_convert`,
/// and `len` must be the corresponding `out_len` value. After this call the pointer is invalid.
#[no_mangle]
pub unsafe extern "C" fn html2pdf_buf_free(buf: *mut u8, len: usize) {
    let _ = catch_unwind(|| {
        if !buf.is_null() && len > 0 {
            unsafe { drop(Vec::from_raw_parts(buf, len, len)) };
        }
    });
}

/// # Safety
/// `err` must be a pointer previously returned via `out_err` from `html2pdf_convert` (or null).
/// After this call the pointer is invalid.
#[no_mangle]
pub unsafe extern "C" fn html2pdf_err_free(err: *mut c_char) {
    let _ = catch_unwind(|| {
        if !err.is_null() {
            unsafe { drop(CString::from_raw(err)) };
        }
    });
}

/// # Safety
/// `pdfs` must point to `count` valid pointers, each pointing to `count`
/// corresponding byte lengths in `lens`. `out_buf`, `out_len`, and `out_err`
/// must be valid, non-null, writable pointers. Caller frees a successful
/// result with `html2pdf_buf_free` and a non-null error with `html2pdf_err_free`.
#[no_mangle]
pub unsafe extern "C" fn html2pdf_merge(
    pdfs: *const *const u8,
    lens: *const usize,
    count: usize,
    out_buf: *mut *mut u8,
    out_len: *mut usize,
    out_err: *mut *mut c_char,
) -> i32 {
    let result = catch_unwind(|| {
        if pdfs.is_null()
            || lens.is_null()
            || out_buf.is_null()
            || out_len.is_null()
            || out_err.is_null()
        {
            return -1;
        }
        let mut docs = Vec::new();
        for i in 0..count {
            let ptr = unsafe { *pdfs.add(i) };
            let len = unsafe { *lens.add(i) };
            if ptr.is_null() {
                return 1;
            }
            let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
            docs.push(slice.to_vec());
        }
        match pdf2html::merge_pdfs(docs) {
            Ok(merged) => {
                let boxed = merged.into_boxed_slice();
                let len = boxed.len();
                let buf = Box::into_raw(boxed) as *mut u8;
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
