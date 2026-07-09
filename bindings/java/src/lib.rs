use jni::objects::{JClass, JObjectArray, JString};
use jni::sys::jbyteArray;
use jni::JNIEnv;
use std::panic::catch_unwind;

#[no_mangle]
pub extern "system" fn Java_com_html2pdf_Html2Pdf_nativeConvert(
    mut env: JNIEnv,
    _class: JClass,
    html: JString,
    font_dirs: JObjectArray,
) -> jbyteArray {
    let result = catch_unwind(std::panic::AssertUnwindSafe(|| {
        let html_str: String = env
            .get_string(&html)
            .map_err(|e| format!("Failed to read HTML string: {e}"))?
            .into();

        let dir_count = env
            .get_array_length(&font_dirs)
            .map_err(|e| format!("Failed to read font_dirs length: {e}"))?;

        let mut dirs = Vec::new();
        for i in 0..dir_count {
            let obj = env
                .get_object_array_element(&font_dirs, i)
                .map_err(|e| format!("Failed to read font dir {i}: {e}"))?;
            let jstr = JString::from(obj);
            let dir: String = env
                .get_string(&jstr)
                .map_err(|e| format!("Failed to convert font dir {i}: {e}"))?
                .into();
            dirs.push(dir.into());
        }

        let options = pdf2html::ConvertOptions {
            font_dirs: dirs,
            ..Default::default()
        };
        pdf2html::convert_html_to_pdf(&html_str, options).map_err(|e| e.to_string())
    }));

    match result {
        Ok(Ok(pdf_bytes)) => match env.byte_array_from_slice(&pdf_bytes) {
            Ok(arr) => arr.into_raw(),
            Err(_) => std::ptr::null_mut(),
        },
        Ok(Err(msg)) => {
            let _ = env.throw_new("com/html2pdf/Html2PdfException", &msg);
            std::ptr::null_mut()
        }
        Err(panic) => {
            let msg = if let Some(s) = panic.downcast_ref::<String>() {
                s.clone()
            } else if let Some(s) = panic.downcast_ref::<&str>() {
                (*s).to_string()
            } else {
                "Unknown panic in html2pdf".to_string()
            };
            let _ = env.throw_new("com/html2pdf/Html2PdfException", &msg);
            std::ptr::null_mut()
        }
    }
}
