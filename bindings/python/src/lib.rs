use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;

#[pyfunction]
#[pyo3(signature = (html, font_dirs=vec![], base_path=None))]
fn convert(
    py: Python<'_>,
    html: &str,
    font_dirs: Vec<String>,
    base_path: Option<String>,
) -> PyResult<Py<PyAny>> {
    let html = html.to_string();
    let options = pdf2html::ConvertOptions {
        font_dirs: font_dirs.into_iter().map(Into::into).collect(),
        base_path: base_path.map(Into::into),
    };

    let pdf_bytes = py
        .allow_threads(move || pdf2html::convert_html_to_pdf(&html, options))
        .map_err(|e| PyRuntimeError::new_err(e.to_string()))?;

    Ok(PyObject::from(pyo3::types::PyBytes::new(py, &pdf_bytes)))
}

#[pyfunction]
fn merge_pdfs(py: Python<'_>, documents: Vec<Vec<u8>>) -> PyResult<Py<PyAny>> {
    let merged = py
        .allow_threads(move || pdf2html::merge_pdfs(documents))
        .map_err(|e| PyRuntimeError::new_err(e.to_string()))?;

    Ok(PyObject::from(pyo3::types::PyBytes::new(py, &merged)))
}

#[pymodule]
fn html2pdf(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(convert, m)?)?;
    m.add_function(wrap_pyfunction!(merge_pdfs, m)?)?;
    Ok(())
}
