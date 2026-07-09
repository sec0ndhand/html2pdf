use napi::bindgen_prelude::*;
use napi_derive::napi;

#[napi(object)]
pub struct ConvertOptions {
    pub font_dirs: Option<Vec<String>>,
}

fn do_convert(html: &str, options: Option<ConvertOptions>) -> Result<Vec<u8>> {
    let opts = pdf2html::ConvertOptions {
        font_dirs: options
            .and_then(|o| o.font_dirs)
            .unwrap_or_default()
            .into_iter()
            .map(Into::into)
            .collect(),
        ..Default::default()
    };

    pdf2html::convert_html_to_pdf(html, opts).map_err(|e| Error::from_reason(e.to_string()))
}

#[napi]
pub fn convert_sync(html: String, options: Option<ConvertOptions>) -> Result<Buffer> {
    do_convert(&html, options).map(Into::into)
}

/// Async conversion. `convert_html_to_pdf` is a CPU-bound, purely
/// synchronous call, so it cannot simply be `.await`ed inside an
/// `async fn` — that would block whichever thread the napi-managed Tokio
/// runtime scheduled us on. Instead we hand it to `spawn_blocking`.
///
/// Note this is `napi::bindgen_prelude::spawn_blocking` (re-exported from
/// napi's internal `tokio_runtime` module when the `async`/`tokio_rt`
/// feature is enabled), not a bare `tokio::task::spawn_blocking`. napi-rs
/// owns and manages its own Tokio runtime internally; it does not expose it
/// as an ambient runtime that an independently-declared `tokio` dependency
/// could safely assume is present, and this crate does not depend on
/// `tokio` directly at all. Using napi's own re-export keeps us on the
/// exact runtime instance napi-rs already spun up for us.
#[napi]
pub async fn convert(html: String, options: Option<ConvertOptions>) -> Result<Buffer> {
    let result = spawn_blocking(move || do_convert(&html, options))
        .await
        .map_err(|e| Error::from_reason(e.to_string()))??;
    Ok(result.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    // `do_convert` is plain Rust (not `#[napi]`), so it can be exercised
    // directly with `cargo test` without spinning up a Node/N-API host —
    // fast feedback ahead of the slower end-to-end JS test suite in
    // `__test__/index.spec.ts`.

    #[test]
    fn converts_simple_html_to_pdf() {
        let pdf = do_convert("<html><body><p>Hello</p></body></html>", None).unwrap();
        assert!(
            pdf.len() > 100,
            "PDF should be non-trivial, got {} bytes",
            pdf.len()
        );
        assert_eq!(&pdf[0..5], b"%PDF-");
    }

    #[test]
    fn accepts_font_dirs_option() {
        let options = ConvertOptions {
            font_dirs: Some(vec!["/nonexistent".to_string()]),
        };
        let pdf = do_convert("<html><body>test</body></html>", Some(options)).unwrap();
        assert_eq!(&pdf[0..5], b"%PDF-");
    }

    #[test]
    fn none_options_uses_defaults() {
        let pdf = do_convert("<html><body>test</body></html>", None).unwrap();
        assert_eq!(&pdf[0..5], b"%PDF-");
    }
}
