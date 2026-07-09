use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;

#[pyfunction]
#[pyo3(signature = (html, font_dirs=vec![]))]
fn convert(py: Python<'_>, html: &str, font_dirs: Vec<String>) -> PyResult<Py<PyAny>> {
    let html = html.to_string();
    let options = pdf2html::ConvertOptions {
        font_dirs: font_dirs.into_iter().map(Into::into).collect(),
        ..Default::default()
    };

    let pdf_bytes = py
        .allow_threads(move || pdf2html::convert_html_to_pdf(&html, options))
        .map_err(|e| PyRuntimeError::new_err(e.to_string()))?;

    Ok(PyObject::from(pyo3::types::PyBytes::new(py, &pdf_bytes)))
}

#[pymodule]
fn html2pdf(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(convert, m)?)?;
    Ok(())
}
