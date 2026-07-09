use magnus::{
    function,
    prelude::*,
    scan_args::{get_kwargs, scan_args},
    value::{InnerValue, Lazy},
    Error, ExceptionClass, RHash, RModule, RString, Ruby, Value,
};
use std::panic::catch_unwind;

static HTML2PDF: Lazy<RModule> = Lazy::new(|ruby| ruby.define_module("Html2Pdf").unwrap());

fn convert(ruby: &Ruby, args: &[Value]) -> Result<RString, Error> {
    let args = scan_args::<(String,), (), (), (), RHash, ()>(args)?;
    let (html,): (String,) = args.required;

    let kw = get_kwargs::<_, (), (Option<Vec<String>>, Option<String>), ()>(
        args.keywords,
        &[],
        &["font_dirs", "base_path"],
    )?;
    let (font_dirs, base_path): (Option<Vec<String>>, Option<String>) = kw.optional;

    let result = catch_unwind(std::panic::AssertUnwindSafe(|| {
        let options = pdf2html::ConvertOptions {
            font_dirs: font_dirs
                .unwrap_or_default()
                .into_iter()
                .map(Into::into)
                .collect(),
            base_path: base_path.map(Into::into),
        };
        pdf2html::convert_html_to_pdf(&html, options)
    }));

    match result {
        Ok(Ok(bytes)) => {
            let rstr = ruby.str_from_slice(&bytes);
            rstr.funcall::<_, _, Value>("force_encoding", ("BINARY",))?;
            Ok(rstr)
        }
        Ok(Err(e)) => {
            let err_class: ExceptionClass = HTML2PDF.get_inner_with(ruby).const_get("Error")?;
            Err(Error::new(err_class, e.to_string()))
        }
        Err(_) => Err(Error::new(
            ruby.exception_runtime_error(),
            "Internal panic in html2pdf",
        )),
    }
}

fn merge_pdfs(ruby: &Ruby, documents: Vec<RString>) -> Result<RString, Error> {
    let result = catch_unwind(std::panic::AssertUnwindSafe(|| {
        let docs: Vec<Vec<u8>> = documents
            .iter()
            .map(|s| unsafe { s.as_slice() }.to_vec())
            .collect();
        pdf2html::merge_pdfs(docs)
    }));

    match result {
        Ok(Ok(bytes)) => {
            let rstr = ruby.str_from_slice(&bytes);
            rstr.funcall::<_, _, Value>("force_encoding", ("BINARY",))?;
            Ok(rstr)
        }
        Ok(Err(e)) => {
            let err_class: ExceptionClass = HTML2PDF.get_inner_with(ruby).const_get("Error")?;
            Err(Error::new(err_class, e.to_string()))
        }
        Err(_) => Err(Error::new(
            ruby.exception_runtime_error(),
            "Internal panic in html2pdf",
        )),
    }
}

#[magnus::init]
fn init(ruby: &Ruby) -> Result<(), Error> {
    let module = HTML2PDF.get_inner_with(ruby);
    module.define_class("Error", ruby.exception_standard_error().as_r_class())?;
    module.define_module_function("convert", function!(convert, -1))?;
    module.define_module_function("merge_pdfs", function!(merge_pdfs, 1))?;
    Ok(())
}
