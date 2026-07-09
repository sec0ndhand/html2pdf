# Cross-Language Bindings Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Create language bindings for the html2pdf Rust library so it can be consumed from Python, Node.js, Java, Kotlin, C#, Go, PHP, Ruby, Swift, and C/C++, with GitHub Actions CI to build packages and attach them to releases.

**Architecture:** A `bindings/` directory contains one crate per language, all workspace members. A C FFI crate (`bindings/c-ffi`) is the foundation — it wraps `pdf2html::convert_html_to_pdf` behind a C-compatible shared library. Python, Node.js, Java, Kotlin, Ruby, and PHP each have their own Rust crate using a language-specific bridge (PyO3, napi-rs, jni-rs, magnus, ext-php-rs). C#, Go, and Swift wrap the C FFI shared library at runtime.

**Tech Stack:** Rust (existing), cbindgen, cargo-c, PyO3, maturin, napi-rs, jni-rs, Interoptopus, purego, ext-php-rs, magnus, rb-sys, UniFFI, cargo-swift, GitHub Actions, softprops/action-gh-release.

## Global Constraints

- Rust edition 2021, MSRV 1.75
- All binding crates depend on the root `pdf2html` crate (path dependency)
- Every `extern "C"` function must use `catch_unwind` to prevent panics crossing the FFI boundary
- Platform targets: `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `x86_64-apple-darwin`, `aarch64-apple-darwin`, `x86_64-pc-windows-msvc`
- No registry publishing yet — GitHub Release artifacts only
- Package names are placeholders pending availability checks

---

## File Map

```
bindings/
├── c-ffi/
│   ├── Cargo.toml
│   ├── src/lib.rs              # C FFI exports (convert, options, free functions)
│   ├── cbindgen.toml           # cbindgen config for header generation
│   └── tests/c_ffi_test.rs     # Rust-side FFI integration tests
├── python/
│   ├── Cargo.toml
│   ├── pyproject.toml          # maturin build config
│   ├── src/lib.rs              # PyO3 module: convert(), Html2PdfError
│   └── tests/test_html2pdf.py  # Python-side tests
├── node/
│   ├── Cargo.toml
│   ├── package.json            # napi-rs package config
│   ├── src/lib.rs              # napi-rs: convert(), convertSync()
│   ├── __test__/index.spec.ts  # Node-side tests
│   └── tsconfig.json
├── java/
│   ├── Cargo.toml
│   ├── src/lib.rs              # JNI native methods
│   ├── java/
│   │   └── com/html2pdf/
│   │       ├── Html2Pdf.java           # Public API class
│   │       ├── ConvertOptions.java     # Options POJO
│   │       └── Html2PdfException.java  # Custom exception
│   └── tests/com/html2pdf/Html2PdfTest.java
├── kotlin/
│   ├── src/
│   │   └── com/html2pdf/Html2Pdf.kt    # Kotlin API wrapping Java JNI
│   ├── build.gradle.kts               # Kotlin build, depends on java binding
│   └── tests/com/html2pdf/Html2PdfTest.kt
├── dotnet/
│   ├── Html2Pdf.cs             # P/Invoke wrapper + public API
│   ├── Html2Pdf.csproj         # .NET project file
│   └── Html2PdfTest.cs         # xUnit tests
├── go/
│   ├── html2pdf.go             # purego wrapper loading C FFI shared lib
│   ├── go.mod
│   └── html2pdf_test.go
├── php/
│   ├── Cargo.toml
│   ├── src/lib.rs              # ext-php-rs extension
│   └── tests/Html2PdfTest.php
├── ruby/
│   ├── Cargo.toml
│   ├── ext/html2pdf/src/lib.rs # magnus native extension
│   ├── lib/html2pdf.rb         # Ruby wrapper
│   ├── html2pdf.gemspec
│   └── test/test_html2pdf.rb
└── swift/
    ├── Cargo.toml
    ├── src/lib.rs              # UniFFI interface
    ├── src/html2pdf.udl        # UniFFI definition file
    ├── Package.swift
    └── Tests/Html2PdfTests/Html2PdfTests.swift

.github/
└── workflows/
    ├── ci.yml                  # cargo test + clippy on every push/PR
    └── release.yml             # build all bindings on v* tag, create GitHub Release
```

---

### Task 1: C FFI Foundation

The C shared library that Python/Node/Java/etc. binding crates DON'T use directly — but C#, Go, and Swift do. Also the raw C/C++ consumer target. This must be built first because 3 language bindings depend on it.

**Files:**
- Create: `bindings/c-ffi/Cargo.toml`
- Create: `bindings/c-ffi/src/lib.rs`
- Create: `bindings/c-ffi/cbindgen.toml`
- Create: `bindings/c-ffi/tests/c_ffi_test.rs`
- Modify: `Cargo.toml` (add `bindings/c-ffi` to workspace members)

**Interfaces:**
- Consumes: `pdf2html::convert_html_to_pdf`, `pdf2html::ConvertOptions`
- Produces: C-callable functions: `html2pdf_options_new`, `html2pdf_options_add_font_dir`, `html2pdf_options_free`, `html2pdf_convert`, `html2pdf_buf_free`, `html2pdf_err_free`

- [ ] **Step 1: Create `bindings/c-ffi/Cargo.toml`**

```toml
[package]
name = "html2pdf-c-ffi"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib", "staticlib"]

[dependencies]
pdf2html = { path = "../.." }

[build-dependencies]
cbindgen = "0.29"
```

- [ ] **Step 2: Create `bindings/c-ffi/cbindgen.toml`**

```toml
language = "C"
header = "/* Auto-generated by cbindgen. Do not edit. */"
include_guard = "HTML2PDF_H"
no_includes = true
sys_includes = ["stdint.h", "stddef.h"]

[export]
prefix = "html2pdf"

[fn]
prefix = "html2pdf_"
```

- [ ] **Step 3: Write the FFI test**

Create `bindings/c-ffi/tests/c_ffi_test.rs`:

```rust
use std::ffi::{CStr, CString};
use std::ptr;

// Link against our own cdylib (Rust can call extern "C" functions from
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
```

- [ ] **Step 4: Run tests to verify they fail**

Run: `cargo test -p html2pdf-c-ffi`
Expected: Compilation failure — functions not defined yet.

- [ ] **Step 5: Implement the C FFI**

Create `bindings/c-ffi/src/lib.rs`:

```rust
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::catch_unwind;
use std::ptr;

pub struct Html2PdfOptions {
    inner: pdf2html::ConvertOptions,
}

#[no_mangle]
pub extern "C" fn html2pdf_options_new() -> *mut Html2PdfOptions {
    Box::into_raw(Box::new(Html2PdfOptions {
        inner: pdf2html::ConvertOptions::default(),
    }))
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
        unsafe { &mut *opts }.inner.font_dirs.push(path_str.into());
    });
    let _ = result;
}

#[no_mangle]
pub extern "C" fn html2pdf_options_free(opts: *mut Html2PdfOptions) {
    if !opts.is_null() {
        unsafe { drop(Box::from_raw(opts)) };
    }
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

    result.unwrap_or(-1)
}

#[no_mangle]
pub extern "C" fn html2pdf_buf_free(buf: *mut u8, len: usize) {
    if !buf.is_null() && len > 0 {
        unsafe { drop(Vec::from_raw_parts(buf, len, len)) };
    }
}

#[no_mangle]
pub extern "C" fn html2pdf_err_free(err: *mut c_char) {
    if !err.is_null() {
        unsafe { drop(CString::from_raw(err)) };
    }
}
```

- [ ] **Step 6: Add c-ffi to workspace members**

In the root `Cargo.toml`, change the workspace members line:

```toml
[workspace]
members = ["crates/*", "cli", "bindings/c-ffi"]
resolver = "2"
```

- [ ] **Step 7: Run tests to verify they pass**

Run: `cargo test -p html2pdf-c-ffi`
Expected: All 3 tests pass.

- [ ] **Step 8: Verify the shared library builds and header generates**

Run: `cargo build -p html2pdf-c-ffi --release`
Then: `ls target/release/libhtml2pdf_c_ffi.{so,dylib,dll} 2>/dev/null || ls target/release/libhtml2pdf_c_ffi.*`
Expected: A shared library file exists.

Run: `cbindgen --crate html2pdf-c-ffi --output target/html2pdf.h`
Expected: A valid C header is generated with all 6 functions declared.

- [ ] **Step 9: Commit**

```bash
git add bindings/c-ffi/ Cargo.toml
git commit -m "feat: add C FFI shared library binding

Exposes html2pdf_convert() and options management functions
behind a C-compatible ABI with cbindgen header generation."
```

---

### Task 2: Python Binding (PyO3 + maturin)

**Files:**
- Create: `bindings/python/Cargo.toml`
- Create: `bindings/python/pyproject.toml`
- Create: `bindings/python/src/lib.rs`
- Create: `bindings/python/tests/test_html2pdf.py`
- Modify: `Cargo.toml` (add `bindings/python` to workspace members)

**Interfaces:**
- Consumes: `pdf2html::convert_html_to_pdf`, `pdf2html::ConvertOptions`
- Produces: Python module `html2pdf` with `convert(html: str, font_dirs: list[str] = []) -> bytes`

- [ ] **Step 1: Create `bindings/python/Cargo.toml`**

```toml
[package]
name = "html2pdf-python"
version = "0.1.0"
edition = "2021"

[lib]
name = "html2pdf"
crate-type = ["cdylib"]

[dependencies]
pdf2html = { path = "../.." }
pyo3 = { version = "0.24", features = ["extension-module"] }
```

- [ ] **Step 2: Create `bindings/python/pyproject.toml`**

```toml
[build-system]
requires = ["maturin>=1.7,<2.0"]
build-backend = "maturin"

[project]
name = "html2pdf"
version = "0.1.0"
description = "Convert HTML/CSS to PDF — no browser, no WebKit, no dependencies"
requires-python = ">=3.8"

[tool.maturin]
features = ["pyo3/extension-module"]
```

- [ ] **Step 3: Write the Python test**

Create `bindings/python/tests/test_html2pdf.py`:

```python
import html2pdf
import pytest


def test_convert_simple_html():
    pdf = html2pdf.convert("<html><body><p>Hello</p></body></html>")
    assert isinstance(pdf, bytes)
    assert len(pdf) > 100
    assert pdf[:5] == b"%PDF-"


def test_convert_with_style():
    html = """
    <html><head><style>
        p { color: navy; font-size: 14px; }
    </style></head>
    <body><p>Styled text</p></body></html>
    """
    pdf = html2pdf.convert(html)
    assert pdf[:5] == b"%PDF-"


def test_convert_empty_body():
    pdf = html2pdf.convert("<html><body></body></html>")
    assert pdf[:5] == b"%PDF-"


def test_convert_with_font_dirs():
    pdf = html2pdf.convert(
        "<html><body><p>test</p></body></html>",
        font_dirs=["/nonexistent/path"],
    )
    assert pdf[:5] == b"%PDF-"


def test_convert_non_string_raises():
    with pytest.raises(TypeError):
        html2pdf.convert(123)
```

- [ ] **Step 4: Implement the PyO3 module**

Create `bindings/python/src/lib.rs`:

```rust
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;

#[pyfunction]
#[pyo3(signature = (html, font_dirs=vec![]))]
fn convert(py: Python<'_>, html: &str, font_dirs: Vec<String>) -> PyResult<Py<PyAny>> {
    let html = html.to_string();
    let options = pdf2html::ConvertOptions {
        font_dirs: font_dirs.into_iter().map(Into::into).collect(),
    };

    let pdf_bytes = py.allow_threads(move || {
        pdf2html::convert_html_to_pdf(&html, options)
    }).map_err(|e| PyRuntimeError::new_err(e.to_string()))?;

    Ok(PyObject::from(pyo3::types::PyBytes::new(py, &pdf_bytes)))
}

#[pymodule]
fn html2pdf(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(convert, m)?)?;
    Ok(())
}
```

- [ ] **Step 5: Add python to workspace members**

In the root `Cargo.toml`:

```toml
[workspace]
members = ["crates/*", "cli", "bindings/c-ffi", "bindings/python"]
```

- [ ] **Step 6: Build with maturin and run tests**

Run:
```bash
cd bindings/python
pip install maturin pytest
maturin develop
pytest tests/test_html2pdf.py -v
```
Expected: All 5 tests pass.

- [ ] **Step 7: Commit**

```bash
git add bindings/python/ Cargo.toml
git commit -m "feat: add Python binding via PyO3 + maturin

Exposes html2pdf.convert(html, font_dirs=[]) -> bytes.
Releases the GIL during conversion for thread safety."
```

---

### Task 3: Node.js/TypeScript Binding (napi-rs)

**Files:**
- Create: `bindings/node/Cargo.toml`
- Create: `bindings/node/package.json`
- Create: `bindings/node/src/lib.rs`
- Create: `bindings/node/__test__/index.spec.ts`
- Create: `bindings/node/tsconfig.json`
- Modify: `Cargo.toml` (add `bindings/node` to workspace members)

**Interfaces:**
- Consumes: `pdf2html::convert_html_to_pdf`, `pdf2html::ConvertOptions`
- Produces: npm package with `convert(html, options?) -> Promise<Buffer>` and `convertSync(html, options?) -> Buffer`

- [ ] **Step 1: Create `bindings/node/Cargo.toml`**

```toml
[package]
name = "html2pdf-node"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
pdf2html = { path = "../.." }
napi = { version = "2", features = ["async"] }
napi-derive = "2"

[build-dependencies]
napi-build = "2"
```

- [ ] **Step 2: Create `bindings/node/build.rs`**

```rust
extern crate napi_build;

fn main() {
    napi_build::setup();
}
```

- [ ] **Step 3: Create `bindings/node/package.json`**

```json
{
  "name": "@html2pdf/core",
  "version": "0.1.0",
  "description": "Convert HTML/CSS to PDF — no browser, no WebKit, no dependencies",
  "main": "index.js",
  "types": "index.d.ts",
  "napi": {
    "name": "html2pdf",
    "triples": {
      "defaults": true,
      "additional": [
        "aarch64-apple-darwin",
        "aarch64-unknown-linux-gnu"
      ]
    }
  },
  "scripts": {
    "build": "napi build --platform --release",
    "test": "node --import tsx __test__/index.spec.ts"
  },
  "devDependencies": {
    "@napi-rs/cli": "^3",
    "tsx": "^4",
    "@types/node": "^22"
  }
}
```

- [ ] **Step 4: Create `bindings/node/tsconfig.json`**

```json
{
  "compilerOptions": {
    "target": "ES2020",
    "module": "ESNext",
    "moduleResolution": "bundler",
    "strict": true,
    "esModuleInterop": true
  }
}
```

- [ ] **Step 5: Write the Node.js test**

Create `bindings/node/__test__/index.spec.ts`:

```typescript
import { convert, convertSync } from '../index.js';
import assert from 'node:assert';
import { describe, it } from 'node:test';

describe('html2pdf', () => {
  describe('convertSync', () => {
    it('converts simple HTML to PDF', () => {
      const pdf = convertSync('<html><body><p>Hello</p></body></html>');
      assert.ok(Buffer.isBuffer(pdf));
      assert.ok(pdf.length > 100);
      assert.strictEqual(pdf.subarray(0, 5).toString(), '%PDF-');
    });

    it('converts HTML with styles', () => {
      const html = `
        <html><head><style>p { color: red; }</style></head>
        <body><p>Styled</p></body></html>
      `;
      const pdf = convertSync(html);
      assert.strictEqual(pdf.subarray(0, 5).toString(), '%PDF-');
    });

    it('accepts font dirs option', () => {
      const pdf = convertSync('<html><body>test</body></html>', {
        fontDirs: ['/nonexistent'],
      });
      assert.strictEqual(pdf.subarray(0, 5).toString(), '%PDF-');
    });
  });

  describe('convert (async)', () => {
    it('converts HTML to PDF asynchronously', async () => {
      const pdf = await convert('<html><body><p>Async</p></body></html>');
      assert.ok(Buffer.isBuffer(pdf));
      assert.strictEqual(pdf.subarray(0, 5).toString(), '%PDF-');
    });

    it('accepts options', async () => {
      const pdf = await convert('<html><body>test</body></html>', {
        fontDirs: [],
      });
      assert.ok(pdf.length > 100);
    });
  });
});
```

- [ ] **Step 6: Implement the napi-rs module**

Create `bindings/node/src/lib.rs`:

```rust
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
    };

    pdf2html::convert_html_to_pdf(html, opts)
        .map_err(|e| Error::from_reason(e.to_string()))
}

#[napi]
pub fn convert_sync(html: String, options: Option<ConvertOptions>) -> Result<Buffer> {
    do_convert(&html, options).map(|v| v.into())
}

#[napi]
pub async fn convert(html: String, options: Option<ConvertOptions>) -> Result<Buffer> {
    let result = tokio::task::spawn_blocking(move || do_convert(&html, options))
        .await
        .map_err(|e| Error::from_reason(e.to_string()))??;
    Ok(result.into())
}
```

- [ ] **Step 7: Add node to workspace members**

In the root `Cargo.toml`:

```toml
[workspace]
members = ["crates/*", "cli", "bindings/c-ffi", "bindings/python", "bindings/node"]
```

- [ ] **Step 8: Build and run tests**

Run:
```bash
cd bindings/node
npm install
npm run build
npm test
```
Expected: All 5 tests pass.

- [ ] **Step 9: Commit**

```bash
git add bindings/node/ Cargo.toml
git commit -m "feat: add Node.js/TypeScript binding via napi-rs

Exposes convert(html, options?) -> Promise<Buffer> (async)
and convertSync(html, options?) -> Buffer. Auto-generates TS types."
```

---

### Task 4: Java Binding (JNI)

**Files:**
- Create: `bindings/java/Cargo.toml`
- Create: `bindings/java/src/lib.rs`
- Create: `bindings/java/java/com/html2pdf/Html2Pdf.java`
- Create: `bindings/java/java/com/html2pdf/ConvertOptions.java`
- Create: `bindings/java/java/com/html2pdf/Html2PdfException.java`
- Create: `bindings/java/tests/com/html2pdf/Html2PdfTest.java`
- Modify: `Cargo.toml` (add `bindings/java` to workspace members)

**Interfaces:**
- Consumes: `pdf2html::convert_html_to_pdf`, `pdf2html::ConvertOptions`
- Produces: `Html2Pdf.convert(String html) -> byte[]` and `Html2Pdf.convert(String html, ConvertOptions options) -> byte[]`

- [ ] **Step 1: Create `bindings/java/Cargo.toml`**

```toml
[package]
name = "html2pdf-java"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
pdf2html = { path = "../.." }
jni = "0.21"
```

- [ ] **Step 2: Create the Java API classes**

Create `bindings/java/java/com/html2pdf/Html2PdfException.java`:

```java
package com.html2pdf;

public class Html2PdfException extends Exception {
    public Html2PdfException(String message) {
        super(message);
    }
}
```

Create `bindings/java/java/com/html2pdf/ConvertOptions.java`:

```java
package com.html2pdf;

import java.util.ArrayList;
import java.util.List;

public class ConvertOptions {
    private final List<String> fontDirs;

    public ConvertOptions() {
        this.fontDirs = new ArrayList<>();
    }

    public ConvertOptions addFontDir(String path) {
        this.fontDirs.add(path);
        return this;
    }

    public List<String> getFontDirs() {
        return fontDirs;
    }
}
```

Create `bindings/java/java/com/html2pdf/Html2Pdf.java`:

```java
package com.html2pdf;

public class Html2Pdf {
    private static boolean loaded = false;

    private static synchronized void ensureLoaded() {
        if (!loaded) {
            System.loadLibrary("html2pdf_java");
            loaded = true;
        }
    }

    public static byte[] convert(String html) throws Html2PdfException {
        return convert(html, new ConvertOptions());
    }

    public static byte[] convert(String html, ConvertOptions options) throws Html2PdfException {
        ensureLoaded();
        return nativeConvert(html, options.getFontDirs().toArray(new String[0]));
    }

    private static native byte[] nativeConvert(String html, String[] fontDirs) throws Html2PdfException;
}
```

- [ ] **Step 3: Write the Java test**

Create `bindings/java/tests/com/html2pdf/Html2PdfTest.java`:

```java
package com.html2pdf;

import static org.junit.jupiter.api.Assertions.*;
import org.junit.jupiter.api.Test;

class Html2PdfTest {
    @Test
    void convertSimpleHtml() throws Html2PdfException {
        byte[] pdf = Html2Pdf.convert("<html><body><p>Hello</p></body></html>");
        assertNotNull(pdf);
        assertTrue(pdf.length > 100);
        assertEquals("%PDF-", new String(pdf, 0, 5));
    }

    @Test
    void convertWithStyles() throws Html2PdfException {
        String html = "<html><head><style>p { color: red; }</style></head>"
            + "<body><p>Styled</p></body></html>";
        byte[] pdf = Html2Pdf.convert(html);
        assertEquals("%PDF-", new String(pdf, 0, 5));
    }

    @Test
    void convertWithFontDirs() throws Html2PdfException {
        ConvertOptions opts = new ConvertOptions().addFontDir("/nonexistent");
        byte[] pdf = Html2Pdf.convert("<html><body>test</body></html>", opts);
        assertEquals("%PDF-", new String(pdf, 0, 5));
    }
}
```

- [ ] **Step 4: Implement the JNI native methods**

Create `bindings/java/src/lib.rs`:

```rust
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
        let html_str: String = env.get_string(&html)
            .map_err(|e| format!("Failed to read HTML string: {e}"))?
            .into();

        let dir_count = env.get_array_length(&font_dirs)
            .map_err(|e| format!("Failed to read font_dirs length: {e}"))?;

        let mut dirs = Vec::new();
        for i in 0..dir_count {
            let obj = env.get_object_array_element(&font_dirs, i)
                .map_err(|e| format!("Failed to read font dir {i}: {e}"))?;
            let jstr = JString::from(obj);
            let dir: String = env.get_string(&jstr)
                .map_err(|e| format!("Failed to convert font dir {i}: {e}"))?
                .into();
            dirs.push(dir.into());
        }

        let options = pdf2html::ConvertOptions { font_dirs: dirs };
        pdf2html::convert_html_to_pdf(&html_str, options)
            .map_err(|e| e.to_string())
    }));

    match result {
        Ok(Ok(pdf_bytes)) => {
            env.byte_array_from_slice(&pdf_bytes)
                .unwrap_or_else(|_| std::ptr::null_mut())
        }
        Ok(Err(msg)) | Err(msg) => {
            let msg = match msg.downcast_ref::<String>() {
                Some(s) => s.clone(),
                None => "Unknown error in html2pdf".into(),
            };
            let _ = env.throw_new("com/html2pdf/Html2PdfException", &msg);
            std::ptr::null_mut()
        }
    }
}
```

- [ ] **Step 5: Add java to workspace members**

In the root `Cargo.toml`:

```toml
[workspace]
members = ["crates/*", "cli", "bindings/c-ffi", "bindings/python", "bindings/node", "bindings/java"]
```

- [ ] **Step 6: Build the native library**

Run: `cargo build -p html2pdf-java --release`
Expected: `target/release/libhtml2pdf_java.{so,dylib,dll}` is produced.

- [ ] **Step 7: Compile and run Java tests**

Run:
```bash
cd bindings/java

# Compile Java sources
javac -d target/classes java/com/html2pdf/*.java

# Download JUnit (one-time)
mkdir -p target/lib
curl -sL -o target/lib/junit-platform-console-standalone.jar \
  "https://repo1.maven.org/maven2/org/junit/platform/junit-platform-console-standalone/1.11.4/junit-platform-console-standalone-1.11.4.jar"

# Compile tests
javac -cp "target/classes:target/lib/*" -d target/test-classes tests/com/html2pdf/Html2PdfTest.java

# Run tests (set library path to find the native lib)
java -cp "target/classes:target/test-classes:target/lib/*" \
  -Djava.library.path=../../target/release \
  org.junit.platform.console.ConsoleLauncher \
  --select-class com.html2pdf.Html2PdfTest
```
Expected: All 3 tests pass.

- [ ] **Step 8: Commit**

```bash
git add bindings/java/ Cargo.toml
git commit -m "feat: add Java binding via JNI

Exposes Html2Pdf.convert(html, options?) returning byte[].
Errors throw Html2PdfException."
```

---

### Task 5: Kotlin Binding

**Files:**
- Create: `bindings/kotlin/src/com/html2pdf/Html2Pdf.kt`
- Create: `bindings/kotlin/build.gradle.kts`
- Create: `bindings/kotlin/tests/com/html2pdf/Html2PdfTest.kt`

**Interfaces:**
- Consumes: Java JNI native library from Task 4 (`libhtml2pdf_java`)
- Produces: `Html2Pdf.convert(html: String, options: ConvertOptions) -> ByteArray`

- [ ] **Step 1: Create `bindings/kotlin/build.gradle.kts`**

```kotlin
plugins {
    kotlin("jvm") version "2.1.0"
}

repositories {
    mavenCentral()
}

dependencies {
    implementation(kotlin("stdlib"))
    testImplementation(kotlin("test"))
    testImplementation("org.junit.jupiter:junit-jupiter:5.11.4")
}

tasks.test {
    useJUnitPlatform()
    systemProperty("java.library.path", "${rootProject.projectDir}/../../target/release")
}

sourceSets {
    main {
        kotlin.srcDir("src")
        java.srcDir("${rootProject.projectDir}/../java/java")
    }
    test {
        kotlin.srcDir("tests")
    }
}
```

- [ ] **Step 2: Write the Kotlin API wrapper**

Create `bindings/kotlin/src/com/html2pdf/Html2Pdf.kt`:

```kotlin
package com.html2pdf

data class KConvertOptions(
    val fontDirs: List<String> = emptyList()
)

object Html2PdfKt {
    fun convert(html: String, options: KConvertOptions = KConvertOptions()): ByteArray {
        val javaOpts = ConvertOptions()
        options.fontDirs.forEach { javaOpts.addFontDir(it) }
        return Html2Pdf.convert(html, javaOpts)
    }
}
```

- [ ] **Step 3: Write the Kotlin test**

Create `bindings/kotlin/tests/com/html2pdf/Html2PdfTest.kt`:

```kotlin
package com.html2pdf

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class Html2PdfKtTest {
    @Test
    fun `convert simple HTML to PDF`() {
        val pdf = Html2PdfKt.convert("<html><body><p>Hello from Kotlin</p></body></html>")
        assertTrue(pdf.size > 100)
        assertEquals("%PDF-", String(pdf, 0, 5))
    }

    @Test
    fun `convert with font dirs`() {
        val opts = KConvertOptions(fontDirs = listOf("/nonexistent"))
        val pdf = Html2PdfKt.convert("<html><body>test</body></html>", opts)
        assertEquals("%PDF-", String(pdf, 0, 5))
    }

    @Test
    fun `convert with styles`() {
        val html = """
            <html><head><style>p { color: navy; }</style></head>
            <body><p>Styled from Kotlin</p></body></html>
        """.trimIndent()
        val pdf = Html2PdfKt.convert(html)
        assertEquals("%PDF-", String(pdf, 0, 5))
    }
}
```

- [ ] **Step 4: Build the Java JNI library if not already built**

Run: `cargo build -p html2pdf-java --release`

- [ ] **Step 5: Run Kotlin tests**

Run:
```bash
cd bindings/kotlin
gradle test
```
Expected: All 3 tests pass.

- [ ] **Step 6: Commit**

```bash
git add bindings/kotlin/
git commit -m "feat: add Kotlin binding wrapping Java JNI

Exposes Html2PdfKt.convert(html, options?) -> ByteArray.
Reuses the Java JNI native library."
```

---

### Task 6: C#/.NET Binding (Interoptopus)

**Files:**
- Create: `bindings/dotnet/Html2Pdf.cs`
- Create: `bindings/dotnet/Html2Pdf.csproj`
- Create: `bindings/dotnet/Html2PdfTest.cs`

**Interfaces:**
- Consumes: C FFI shared library from Task 1 (`libhtml2pdf_c_ffi`)
- Produces: `Html2Pdf.Convert(string html, ConvertOptions? options) -> byte[]`

- [ ] **Step 1: Create `bindings/dotnet/Html2Pdf.csproj`**

```xml
<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <TargetFramework>net8.0</TargetFramework>
    <RootNamespace>Html2Pdf</RootNamespace>
    <IsPackable>true</IsPackable>
    <PackageId>Html2Pdf</PackageId>
    <Version>0.1.0</Version>
    <Description>Convert HTML/CSS to PDF — no browser, no WebKit, no dependencies</Description>
  </PropertyGroup>
  <ItemGroup>
    <PackageReference Include="Microsoft.NET.Test.Sdk" Version="17.12.0" />
    <PackageReference Include="xunit" Version="2.9.3" />
    <PackageReference Include="xunit.runner.visualstudio" Version="3.0.2" />
  </ItemGroup>
</Project>
```

- [ ] **Step 2: Write the P/Invoke wrapper**

Create `bindings/dotnet/Html2Pdf.cs`:

```csharp
using System;
using System.Runtime.InteropServices;
using System.Text;

namespace Html2Pdf
{
    public class Html2PdfException : Exception
    {
        public Html2PdfException(string message) : base(message) { }
    }

    public class ConvertOptions
    {
        public List<string> FontDirs { get; set; } = new();
    }

    public static class Html2PdfConverter
    {
        private const string LibName = "html2pdf_c_ffi";

        [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
        private static extern IntPtr html2pdf_options_new();

        [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
        private static extern void html2pdf_options_add_font_dir(IntPtr opts, byte[] path);

        [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
        private static extern void html2pdf_options_free(IntPtr opts);

        [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
        private static extern int html2pdf_convert(
            byte[] html,
            IntPtr opts,
            out IntPtr outBuf,
            out nuint outLen,
            out IntPtr outErr);

        [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
        private static extern void html2pdf_buf_free(IntPtr buf, nuint len);

        [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
        private static extern void html2pdf_err_free(IntPtr err);

        public static byte[] Convert(string html, ConvertOptions? options = null)
        {
            var opts = html2pdf_options_new();
            try
            {
                if (options != null)
                {
                    foreach (var dir in options.FontDirs)
                    {
                        var dirBytes = Encoding.UTF8.GetBytes(dir + '\0');
                        html2pdf_options_add_font_dir(opts, dirBytes);
                    }
                }

                var htmlBytes = Encoding.UTF8.GetBytes(html + '\0');
                var rc = html2pdf_convert(htmlBytes, opts, out var buf, out var len, out var err);

                if (rc != 0)
                {
                    var msg = err != IntPtr.Zero
                        ? Marshal.PtrToStringUTF8(err) ?? "Unknown error"
                        : "Conversion failed";
                    if (err != IntPtr.Zero) html2pdf_err_free(err);
                    throw new Html2PdfException(msg);
                }

                var result = new byte[(int)len];
                Marshal.Copy(buf, result, 0, (int)len);
                html2pdf_buf_free(buf, len);
                return result;
            }
            finally
            {
                html2pdf_options_free(opts);
            }
        }
    }
}
```

- [ ] **Step 3: Write the test**

Create `bindings/dotnet/Html2PdfTest.cs`:

```csharp
using Xunit;

namespace Html2Pdf.Tests
{
    public class Html2PdfTest
    {
        [Fact]
        public void ConvertSimpleHtml()
        {
            var pdf = Html2PdfConverter.Convert("<html><body><p>Hello</p></body></html>");
            Assert.NotNull(pdf);
            Assert.True(pdf.Length > 100);
            Assert.Equal("%PDF-", System.Text.Encoding.ASCII.GetString(pdf, 0, 5));
        }

        [Fact]
        public void ConvertWithStyles()
        {
            var html = @"<html><head><style>p { color: red; }</style></head>
                <body><p>Styled</p></body></html>";
            var pdf = Html2PdfConverter.Convert(html);
            Assert.Equal("%PDF-", System.Text.Encoding.ASCII.GetString(pdf, 0, 5));
        }

        [Fact]
        public void ConvertWithFontDirs()
        {
            var opts = new ConvertOptions { FontDirs = { "/nonexistent" } };
            var pdf = Html2PdfConverter.Convert("<html><body>test</body></html>", opts);
            Assert.Equal("%PDF-", System.Text.Encoding.ASCII.GetString(pdf, 0, 5));
        }
    }
}
```

- [ ] **Step 4: Build the C FFI library if not already built**

Run: `cargo build -p html2pdf-c-ffi --release`

- [ ] **Step 5: Run .NET tests**

Run:
```bash
cd bindings/dotnet
dotnet test -e LD_LIBRARY_PATH=../../target/release -e DYLD_LIBRARY_PATH=../../target/release
```
Expected: All 3 tests pass.

- [ ] **Step 6: Commit**

```bash
git add bindings/dotnet/
git commit -m "feat: add C#/.NET binding via P/Invoke

Exposes Html2PdfConverter.Convert(html, options?) -> byte[].
Wraps the C FFI shared library via DllImport."
```

---

### Task 7: Go Binding (purego)

**Files:**
- Create: `bindings/go/html2pdf.go`
- Create: `bindings/go/go.mod`
- Create: `bindings/go/html2pdf_test.go`

**Interfaces:**
- Consumes: C FFI shared library from Task 1 (`libhtml2pdf_c_ffi`)
- Produces: `html2pdf.Convert(html string, opts ...Option) ([]byte, error)`

- [ ] **Step 1: Create `bindings/go/go.mod`**

```
module github.com/sec0ndhand/html2pdf/bindings/go

go 1.21

require github.com/ebitengine/purego v0.8.2
```

- [ ] **Step 2: Write the Go test**

Create `bindings/go/html2pdf_test.go`:

```go
package html2pdf

import (
	"bytes"
	"testing"
)

func TestConvertSimpleHTML(t *testing.T) {
	pdf, err := Convert("<html><body><p>Hello from Go</p></body></html>")
	if err != nil {
		t.Fatalf("Convert failed: %v", err)
	}
	if len(pdf) < 100 {
		t.Fatalf("PDF too small: %d bytes", len(pdf))
	}
	if !bytes.HasPrefix(pdf, []byte("%PDF-")) {
		t.Fatal("Not a valid PDF")
	}
}

func TestConvertWithFontDirs(t *testing.T) {
	pdf, err := Convert("<html><body>test</body></html>", WithFontDir("/nonexistent"))
	if err != nil {
		t.Fatalf("Convert failed: %v", err)
	}
	if !bytes.HasPrefix(pdf, []byte("%PDF-")) {
		t.Fatal("Not a valid PDF")
	}
}

func TestConvertWithStyles(t *testing.T) {
	html := `<html><head><style>p { color: navy; }</style></head>
		<body><p>Styled from Go</p></body></html>`
	pdf, err := Convert(html)
	if err != nil {
		t.Fatalf("Convert failed: %v", err)
	}
	if !bytes.HasPrefix(pdf, []byte("%PDF-")) {
		t.Fatal("Not a valid PDF")
	}
}
```

- [ ] **Step 3: Implement the Go wrapper**

Create `bindings/go/html2pdf.go`:

```go
package html2pdf

import (
	"fmt"
	"os"
	"path/filepath"
	"runtime"
	"unsafe"

	"github.com/ebitengine/purego"
)

type Option func(*options)

type options struct {
	fontDirs []string
}

func WithFontDir(dir string) Option {
	return func(o *options) {
		o.fontDirs = append(o.fontDirs, dir)
	}
}

var (
	fnOptionsNew     func() uintptr
	fnOptionsAddDir  func(uintptr, string)
	fnOptionsFree    func(uintptr)
	fnConvert        func(string, uintptr, *uintptr, *uintptr, *uintptr) int32
	fnBufFree        func(uintptr, uintptr)
	fnErrFree        func(uintptr)
)

func init() {
	libName := libFileName()
	
	// Look for the library next to the binary, then in common paths
	searchPaths := []string{
		libName,
		filepath.Join("..", "..", "target", "release", libName),
	}

	if envPath := os.Getenv("HTML2PDF_LIB_PATH"); envPath != "" {
		searchPaths = append([]string{filepath.Join(envPath, libName)}, searchPaths...)
	}

	var lib uintptr
	var err error
	for _, p := range searchPaths {
		lib, err = purego.Dlopen(p, purego.RTLD_LAZY)
		if err == nil {
			break
		}
	}
	if err != nil {
		panic(fmt.Sprintf("html2pdf: failed to load %s: %v", libName, err))
	}

	purego.RegisterLibFunc(&fnOptionsNew, lib, "html2pdf_options_new")
	purego.RegisterLibFunc(&fnOptionsAddDir, lib, "html2pdf_options_add_font_dir")
	purego.RegisterLibFunc(&fnOptionsFree, lib, "html2pdf_options_free")
	purego.RegisterLibFunc(&fnConvert, lib, "html2pdf_convert")
	purego.RegisterLibFunc(&fnBufFree, lib, "html2pdf_buf_free")
	purego.RegisterLibFunc(&fnErrFree, lib, "html2pdf_err_free")
}

func libFileName() string {
	switch runtime.GOOS {
	case "darwin":
		return "libhtml2pdf_c_ffi.dylib"
	case "windows":
		return "html2pdf_c_ffi.dll"
	default:
		return "libhtml2pdf_c_ffi.so"
	}
}

func Convert(html string, opts ...Option) ([]byte, error) {
	o := &options{}
	for _, opt := range opts {
		opt(o)
	}

	optsPtr := fnOptionsNew()
	defer fnOptionsFree(optsPtr)

	for _, dir := range o.fontDirs {
		fnOptionsAddDir(optsPtr, dir)
	}

	var bufPtr, lenPtr, errPtr uintptr
	rc := fnConvert(html, optsPtr, &bufPtr, &lenPtr, &errPtr)

	if rc != 0 {
		if errPtr != 0 {
			msg := goString(errPtr)
			fnErrFree(errPtr)
			return nil, fmt.Errorf("html2pdf: %s", msg)
		}
		return nil, fmt.Errorf("html2pdf: conversion failed (code %d)", rc)
	}

	length := int(lenPtr)
	result := make([]byte, length)
	copy(result, unsafe.Slice((*byte)(unsafe.Pointer(bufPtr)), length))
	fnBufFree(bufPtr, lenPtr)

	return result, nil
}

func goString(ptr uintptr) string {
	if ptr == 0 {
		return ""
	}
	var length int
	for {
		b := *(*byte)(unsafe.Pointer(ptr + uintptr(length)))
		if b == 0 {
			break
		}
		length++
	}
	return string(unsafe.Slice((*byte)(unsafe.Pointer(ptr)), length))
}
```

- [ ] **Step 4: Build the C FFI library if not already built**

Run: `cargo build -p html2pdf-c-ffi --release`

- [ ] **Step 5: Run Go tests**

Run:
```bash
cd bindings/go
go mod tidy
HTML2PDF_LIB_PATH=../../target/release go test -v
```
Expected: All 3 tests pass.

- [ ] **Step 6: Commit**

```bash
git add bindings/go/
git commit -m "feat: add Go binding via purego (no CGo required)

Exposes html2pdf.Convert(html, opts...) -> ([]byte, error).
Loads the C FFI shared library dynamically via purego."
```

---

### Task 8: PHP Binding (ext-php-rs)

**Files:**
- Create: `bindings/php/Cargo.toml`
- Create: `bindings/php/src/lib.rs`
- Create: `bindings/php/tests/Html2PdfTest.php`
- Modify: `Cargo.toml` (add `bindings/php` to workspace members)

**Interfaces:**
- Consumes: `pdf2html::convert_html_to_pdf`, `pdf2html::ConvertOptions`
- Produces: PHP function `html2pdf_convert(string $html, array $fontDirs = []): string`

- [ ] **Step 1: Create `bindings/php/Cargo.toml`**

```toml
[package]
name = "html2pdf-php"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]
name = "html2pdf"

[dependencies]
pdf2html = { path = "../.." }
ext-php-rs = "0.13"
```

- [ ] **Step 2: Write the PHP test**

Create `bindings/php/tests/Html2PdfTest.php`:

```php
<?php

use PHPUnit\Framework\TestCase;

class Html2PdfTest extends TestCase
{
    public function testConvertSimpleHtml(): void
    {
        $pdf = html2pdf_convert('<html><body><p>Hello from PHP</p></body></html>');
        $this->assertIsString($pdf);
        $this->assertGreaterThan(100, strlen($pdf));
        $this->assertStringStartsWith('%PDF-', $pdf);
    }

    public function testConvertWithStyles(): void
    {
        $html = '<html><head><style>p { color: red; }</style></head>
            <body><p>Styled</p></body></html>';
        $pdf = html2pdf_convert($html);
        $this->assertStringStartsWith('%PDF-', $pdf);
    }

    public function testConvertWithFontDirs(): void
    {
        $pdf = html2pdf_convert('<html><body>test</body></html>', ['/nonexistent']);
        $this->assertStringStartsWith('%PDF-', $pdf);
    }
}
```

- [ ] **Step 3: Implement the ext-php-rs extension**

Create `bindings/php/src/lib.rs`:

```rust
use ext_php_rs::prelude::*;
use std::panic::catch_unwind;

#[php_function]
pub fn html2pdf_convert(html: &str, font_dirs: Option<Vec<String>>) -> PhpResult<String> {
    let result = catch_unwind(std::panic::AssertUnwindSafe(|| {
        let options = pdf2html::ConvertOptions {
            font_dirs: font_dirs
                .unwrap_or_default()
                .into_iter()
                .map(Into::into)
                .collect(),
        };
        pdf2html::convert_html_to_pdf(html, options)
    }));

    match result {
        Ok(Ok(bytes)) => {
            // PHP strings are binary-safe, so we can return raw bytes as a string
            Ok(unsafe { String::from_utf8_unchecked(bytes) })
        }
        Ok(Err(e)) => Err(PhpException::default(e.to_string())),
        Err(_) => Err(PhpException::default("Internal panic in html2pdf".into())),
    }
}

#[php_module]
pub fn get_module(module: ModuleBuilder) -> ModuleBuilder {
    module
}
```

- [ ] **Step 4: Add php to workspace members**

In the root `Cargo.toml`:

```toml
[workspace]
members = ["crates/*", "cli", "bindings/c-ffi", "bindings/python", "bindings/node", "bindings/java", "bindings/php"]
```

- [ ] **Step 5: Build the extension**

Run: `cargo build -p html2pdf-php --release`
Expected: `target/release/libhtml2pdf.{so,dylib}` is produced.

- [ ] **Step 6: Run PHP tests** (requires PHP + PHPUnit installed)

Run:
```bash
cd bindings/php
php -dextension=../../target/release/libhtml2pdf.so \
  vendor/bin/phpunit tests/Html2PdfTest.php
```
Expected: All 3 tests pass (skip if PHP not available locally — CI will test).

- [ ] **Step 7: Commit**

```bash
git add bindings/php/ Cargo.toml
git commit -m "feat: add PHP binding via ext-php-rs

Exposes html2pdf_convert(\$html, \$fontDirs) as a native PHP extension."
```

---

### Task 9: Ruby Binding (magnus + rb-sys)

**Files:**
- Create: `bindings/ruby/Cargo.toml`
- Create: `bindings/ruby/ext/html2pdf/src/lib.rs`
- Create: `bindings/ruby/ext/html2pdf/Cargo.toml` (symlink or redirect)
- Create: `bindings/ruby/lib/html2pdf.rb`
- Create: `bindings/ruby/html2pdf.gemspec`
- Create: `bindings/ruby/Rakefile`
- Create: `bindings/ruby/test/test_html2pdf.rb`
- Modify: `Cargo.toml` (add `bindings/ruby/ext/html2pdf` to workspace members)

**Interfaces:**
- Consumes: `pdf2html::convert_html_to_pdf`, `pdf2html::ConvertOptions`
- Produces: `Html2Pdf.convert(html, font_dirs: []) -> String` (binary string)

- [ ] **Step 1: Create `bindings/ruby/ext/html2pdf/Cargo.toml`**

```toml
[package]
name = "html2pdf-ruby"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
pdf2html = { path = "../../../.." }
magnus = { version = "0.7", features = ["rb-sys"] }
```

- [ ] **Step 2: Create `bindings/ruby/html2pdf.gemspec`**

```ruby
Gem::Specification.new do |spec|
  spec.name    = "html2pdf"
  spec.version = "0.1.0"
  spec.summary = "Convert HTML/CSS to PDF — no browser, no WebKit, no dependencies"
  spec.authors = ["sec0ndhand"]
  spec.license = "MIT"

  spec.files = Dir["lib/**/*.rb", "ext/**/*.{rs,toml}", "Cargo.*"]
  spec.require_paths = ["lib"]

  spec.extensions = ["ext/html2pdf/Cargo.toml"]
  spec.required_ruby_version = ">= 3.1"

  spec.add_dependency "rb_sys", "~> 0.9"
end
```

- [ ] **Step 3: Create `bindings/ruby/Rakefile`**

```ruby
require "rake/testtask"
require "rb_sys/extensiontask"

RbSys::ExtensionTask.new("html2pdf") do |ext|
  ext.lib_dir = "lib/html2pdf"
end

Rake::TestTask.new do |t|
  t.libs << "test"
  t.test_files = FileList["test/test_*.rb"]
end

task default: %i[compile test]
```

- [ ] **Step 4: Create `bindings/ruby/lib/html2pdf.rb`**

```ruby
require_relative "html2pdf/html2pdf"

module Html2Pdf
  class Error < StandardError; end
end
```

- [ ] **Step 5: Write the Ruby test**

Create `bindings/ruby/test/test_html2pdf.rb`:

```ruby
require "minitest/autorun"
require "html2pdf"

class TestHtml2Pdf < Minitest::Test
  def test_convert_simple_html
    pdf = Html2Pdf.convert("<html><body><p>Hello from Ruby</p></body></html>")
    assert_kind_of String, pdf
    assert pdf.bytesize > 100
    assert_equal "%PDF-", pdf.byteslice(0, 5)
  end

  def test_convert_with_styles
    html = '<html><head><style>p { color: red; }</style></head>
      <body><p>Styled</p></body></html>'
    pdf = Html2Pdf.convert(html)
    assert_equal "%PDF-", pdf.byteslice(0, 5)
  end

  def test_convert_with_font_dirs
    pdf = Html2Pdf.convert("<html><body>test</body></html>", font_dirs: ["/nonexistent"])
    assert_equal "%PDF-", pdf.byteslice(0, 5)
  end
end
```

- [ ] **Step 6: Implement the magnus extension**

Create `bindings/ruby/ext/html2pdf/src/lib.rs`:

```rust
use magnus::{function, prelude::*, value::Lazy, Error, RModule, Ruby};
use std::panic::catch_unwind;

static HTML2PDF: Lazy<RModule> =
    Lazy::new(|ruby| ruby.define_module("Html2Pdf").unwrap());

fn convert(ruby: &Ruby, args: &[magnus::Value]) -> Result<magnus::RString, Error> {
    let (html, font_dirs): (String, Option<Vec<String>>) = if args.len() == 1 {
        (args[0].try_convert()?, None)
    } else if args.len() == 2 {
        let html: String = args[0].try_convert()?;
        // Second arg is a keyword hash with font_dirs key
        let hash: magnus::RHash = args[1].try_convert()?;
        let dirs: Option<Vec<String>> = hash
            .lookup::<_, Option<Vec<String>>>(ruby.intern("font_dirs"))
            .unwrap_or(None);
        (html, dirs)
    } else {
        return Err(Error::new(
            ruby.exception_arg_error(),
            format!("wrong number of arguments (given {}, expected 1..2)", args.len()),
        ));
    };

    let result = catch_unwind(std::panic::AssertUnwindSafe(|| {
        let options = pdf2html::ConvertOptions {
            font_dirs: font_dirs
                .unwrap_or_default()
                .into_iter()
                .map(Into::into)
                .collect(),
        };
        pdf2html::convert_html_to_pdf(&html, options)
    }));

    match result {
        Ok(Ok(bytes)) => {
            let rstr = ruby.str_from_slice(&bytes);
            rstr.funcall::<_, _, magnus::Value>("force_encoding", ("BINARY",))?;
            Ok(rstr)
        }
        Ok(Err(e)) => {
            let err_class = HTML2PDF.get_inner_with(ruby).const_get::<_, magnus::RClass>("Error")?;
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
    module.define_class("Error", ruby.exception_standard_error())?;
    module.define_module_function("convert", function!(convert, -1))?;
    Ok(())
}
```

- [ ] **Step 7: Add ruby to workspace members**

In the root `Cargo.toml`:

```toml
[workspace]
members = ["crates/*", "cli", "bindings/c-ffi", "bindings/python", "bindings/node", "bindings/java", "bindings/php", "bindings/ruby/ext/html2pdf"]
```

- [ ] **Step 8: Build and run Ruby tests**

Run:
```bash
cd bindings/ruby
bundle install  # or: gem install rb_sys rake minitest
rake
```
Expected: All 3 tests pass.

- [ ] **Step 9: Commit**

```bash
git add bindings/ruby/ Cargo.toml
git commit -m "feat: add Ruby binding via magnus + rb-sys

Exposes Html2Pdf.convert(html, font_dirs: []) -> String (binary).
Native gem extension compiled via rb_sys."
```

---

### Task 10: Swift Binding (UniFFI + cargo-swift)

**Files:**
- Create: `bindings/swift/Cargo.toml`
- Create: `bindings/swift/src/lib.rs`
- Create: `bindings/swift/src/html2pdf.udl`
- Create: `bindings/swift/build.rs`
- Create: `bindings/swift/Package.swift`
- Create: `bindings/swift/Tests/Html2PdfTests/Html2PdfTests.swift`
- Modify: `Cargo.toml` (add `bindings/swift` to workspace members)

**Interfaces:**
- Consumes: `pdf2html::convert_html_to_pdf`, `pdf2html::ConvertOptions`
- Produces: Swift function `convert(html: String, fontDirs: [String]) throws -> Data`

- [ ] **Step 1: Create `bindings/swift/Cargo.toml`**

```toml
[package]
name = "html2pdf-swift"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib", "staticlib"]
name = "html2pdf_swift"

[dependencies]
pdf2html = { path = "../.." }
uniffi = "0.29"

[build-dependencies]
uniffi = { version = "0.29", features = ["build"] }
```

- [ ] **Step 2: Create the UDL interface definition**

Create `bindings/swift/src/html2pdf.udl`:

```
namespace html2pdf {
    [Throws=Html2PdfError]
    sequence<u8> convert(string html, sequence<string> font_dirs);
};

[Error]
enum Html2PdfError {
    "ConversionFailed",
};
```

- [ ] **Step 3: Create `bindings/swift/build.rs`**

```rust
fn main() {
    uniffi::generate_scaffolding("src/html2pdf.udl").unwrap();
}
```

- [ ] **Step 4: Implement the UniFFI exports**

Create `bindings/swift/src/lib.rs`:

```rust
uniffi::include_scaffolding!("html2pdf");

#[derive(Debug, thiserror::Error)]
pub enum Html2PdfError {
    #[error("{0}")]
    ConversionFailed(String),
}

pub fn convert(html: String, font_dirs: Vec<String>) -> Result<Vec<u8>, Html2PdfError> {
    let options = pdf2html::ConvertOptions {
        font_dirs: font_dirs.into_iter().map(Into::into).collect(),
    };
    pdf2html::convert_html_to_pdf(&html, options)
        .map_err(|e| Html2PdfError::ConversionFailed(e.to_string()))
}
```

- [ ] **Step 5: Create `bindings/swift/Package.swift`**

```swift
// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Html2Pdf",
    products: [
        .library(name: "Html2Pdf", targets: ["Html2Pdf"]),
    ],
    targets: [
        .binaryTarget(
            name: "Html2PdfFFI",
            path: "Html2PdfFFI.xcframework"
        ),
        .target(
            name: "Html2Pdf",
            dependencies: ["Html2PdfFFI"]
        ),
        .testTarget(
            name: "Html2PdfTests",
            dependencies: ["Html2Pdf"]
        ),
    ]
)
```

- [ ] **Step 6: Write the Swift test**

Create `bindings/swift/Tests/Html2PdfTests/Html2PdfTests.swift`:

```swift
import XCTest
@testable import Html2Pdf

final class Html2PdfTests: XCTestCase {
    func testConvertSimpleHtml() throws {
        let pdf = try convert(html: "<html><body><p>Hello from Swift</p></body></html>", fontDirs: [])
        XCTAssertGreaterThan(pdf.count, 100)
        XCTAssertEqual(String(bytes: Array(pdf.prefix(5)), encoding: .ascii), "%PDF-")
    }

    func testConvertWithStyles() throws {
        let html = """
        <html><head><style>p { color: red; }</style></head>
        <body><p>Styled</p></body></html>
        """
        let pdf = try convert(html: html, fontDirs: [])
        XCTAssertEqual(String(bytes: Array(pdf.prefix(5)), encoding: .ascii), "%PDF-")
    }

    func testConvertWithFontDirs() throws {
        let pdf = try convert(html: "<html><body>test</body></html>", fontDirs: ["/nonexistent"])
        XCTAssertEqual(String(bytes: Array(pdf.prefix(5)), encoding: .ascii), "%PDF-")
    }
}
```

- [ ] **Step 7: Add swift to workspace members**

In the root `Cargo.toml`:

```toml
[workspace]
members = ["crates/*", "cli", "bindings/c-ffi", "bindings/python", "bindings/node", "bindings/java", "bindings/php", "bindings/ruby/ext/html2pdf", "bindings/swift"]
```

- [ ] **Step 8: Build the Rust library**

Run: `cargo build -p html2pdf-swift --release`
Expected: Compiles successfully.

Note: Full Swift testing requires `cargo-swift` to generate the XCFramework. For local dev:
```bash
cargo install cargo-swift
cargo swift package --platforms macos --name Html2Pdf
swift test
```

- [ ] **Step 9: Commit**

```bash
git add bindings/swift/ Cargo.toml
git commit -m "feat: add Swift binding via UniFFI

Exposes convert(html:fontDirs:) throws -> [UInt8].
Uses cargo-swift for XCFramework packaging."
```

---

### Task 11: GitHub Actions CI

**Files:**
- Create: `.github/workflows/ci.yml`
- Create: `.github/workflows/release.yml`

**Interfaces:**
- Consumes: All binding crates from Tasks 1–10
- Produces: GitHub Release with all language packages attached as artifacts

- [ ] **Step 1: Create `.github/workflows/ci.yml`**

```yaml
name: CI

on:
  push:
    branches: [main]
  pull_request:

env:
  CARGO_TERM_COLOR: always

jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - uses: dtolnay/rust-toolchain@stable

      - uses: Swatinem/rust-cache@v2

      - name: Check formatting
        run: cargo fmt --all -- --check

      - name: Clippy
        run: cargo clippy --workspace -- -D warnings

      - name: Test
        run: cargo test --workspace
```

- [ ] **Step 2: Create `.github/workflows/release.yml`**

```yaml
name: Release

on:
  push:
    tags: ['v*']

permissions:
  contents: write

env:
  CARGO_TERM_COLOR: always

jobs:
  # Phase 1: Build C FFI shared library for all platforms
  build-native:
    strategy:
      fail-fast: false
      matrix:
        include:
          - target: x86_64-unknown-linux-gnu
            os: ubuntu-latest
          - target: aarch64-unknown-linux-gnu
            os: ubuntu-latest
            cross: true
          - target: x86_64-apple-darwin
            os: macos-13
          - target: aarch64-apple-darwin
            os: macos-14
          - target: x86_64-pc-windows-msvc
            os: windows-latest

    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          targets: ${{ matrix.target }}
      - uses: Swatinem/rust-cache@v2
        with:
          key: ${{ matrix.target }}

      - name: Install cross
        if: matrix.cross
        run: cargo install cross --git https://github.com/cross-rs/cross

      - name: Build C FFI
        run: |
          if [ "${{ matrix.cross }}" = "true" ]; then
            cross build -p html2pdf-c-ffi --release --target ${{ matrix.target }}
          else
            cargo build -p html2pdf-c-ffi --release --target ${{ matrix.target }}
          fi
        shell: bash

      - name: Build CLI
        run: |
          if [ "${{ matrix.cross }}" = "true" ]; then
            cross build -p pdf2html-cli --release --target ${{ matrix.target }}
          else
            cargo build -p pdf2html-cli --release --target ${{ matrix.target }}
          fi
        shell: bash

      - name: Generate C header
        if: matrix.target == 'x86_64-unknown-linux-gnu'
        run: |
          cargo install cbindgen
          cbindgen --crate html2pdf-c-ffi --output html2pdf.h

      - name: Package artifacts (unix)
        if: runner.os != 'Windows'
        run: |
          mkdir -p staging
          cp target/${{ matrix.target }}/release/libhtml2pdf_c_ffi.* staging/ 2>/dev/null || true
          cp target/${{ matrix.target }}/release/pdf2html-cli staging/ 2>/dev/null || true
          cp html2pdf.h staging/ 2>/dev/null || true
          tar czf html2pdf-${{ matrix.target }}.tar.gz -C staging .
        shell: bash

      - name: Package artifacts (windows)
        if: runner.os == 'Windows'
        run: |
          mkdir staging
          copy target\${{ matrix.target }}\release\html2pdf_c_ffi.dll staging\ 2>nul
          copy target\${{ matrix.target }}\release\html2pdf_c_ffi.dll.lib staging\ 2>nul
          copy target\${{ matrix.target }}\release\pdf2html-cli.exe staging\ 2>nul
          7z a html2pdf-${{ matrix.target }}.zip staging\*
        shell: cmd

      - uses: actions/upload-artifact@v4
        with:
          name: native-${{ matrix.target }}
          path: html2pdf-${{ matrix.target }}.*

  # Phase 2a: Python wheels
  build-python:
    strategy:
      fail-fast: false
      matrix:
        include:
          - os: ubuntu-latest
            target: x86_64
          - os: ubuntu-latest
            target: aarch64
          - os: macos-13
            target: x86_64
          - os: macos-14
            target: aarch64
          - os: windows-latest
            target: x64

    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4

      - uses: PyO3/maturin-action@v1
        with:
          working-directory: bindings/python
          target: ${{ matrix.target }}
          args: --release --out dist
          manylinux: auto

      - uses: actions/upload-artifact@v4
        with:
          name: python-${{ matrix.os }}-${{ matrix.target }}
          path: bindings/python/dist/*.whl

  # Phase 2b: Node.js native addons
  build-node:
    strategy:
      fail-fast: false
      matrix:
        include:
          - os: ubuntu-latest
            target: x86_64-unknown-linux-gnu
          - os: ubuntu-latest
            target: aarch64-unknown-linux-gnu
            cross: true
          - os: macos-13
            target: x86_64-apple-darwin
          - os: macos-14
            target: aarch64-apple-darwin
          - os: windows-latest
            target: x86_64-pc-windows-msvc

    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with:
          node-version: 22
      - uses: dtolnay/rust-toolchain@stable
        with:
          targets: ${{ matrix.target }}
      - uses: Swatinem/rust-cache@v2
        with:
          key: node-${{ matrix.target }}

      - name: Install dependencies
        working-directory: bindings/node
        run: npm install

      - name: Build
        working-directory: bindings/node
        run: |
          if [ "${{ matrix.cross }}" = "true" ]; then
            npx napi build --platform --release --target ${{ matrix.target }} --use-napi-cross
          else
            npx napi build --platform --release --target ${{ matrix.target }}
          fi
        shell: bash

      - uses: actions/upload-artifact@v4
        with:
          name: node-${{ matrix.target }}
          path: bindings/node/*.node

  # Phase 2c: Java JNI
  build-java:
    needs: build-native
    strategy:
      fail-fast: false
      matrix:
        include:
          - target: x86_64-unknown-linux-gnu
            os: ubuntu-latest
          - target: aarch64-unknown-linux-gnu
            os: ubuntu-latest
            cross: true
          - target: x86_64-apple-darwin
            os: macos-13
          - target: aarch64-apple-darwin
            os: macos-14
          - target: x86_64-pc-windows-msvc
            os: windows-latest

    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          targets: ${{ matrix.target }}
      - uses: Swatinem/rust-cache@v2
        with:
          key: java-${{ matrix.target }}

      - name: Install cross
        if: matrix.cross
        run: cargo install cross --git https://github.com/cross-rs/cross

      - name: Build JNI library
        run: |
          if [ "${{ matrix.cross }}" = "true" ]; then
            cross build -p html2pdf-java --release --target ${{ matrix.target }}
          else
            cargo build -p html2pdf-java --release --target ${{ matrix.target }}
          fi
        shell: bash

      - uses: actions/upload-artifact@v4
        with:
          name: java-${{ matrix.target }}
          path: |
            target/${{ matrix.target }}/release/*html2pdf_java*
            bindings/java/java/**/*.java

  # Phase 2d: Ruby gems
  build-ruby:
    strategy:
      fail-fast: false
      matrix:
        platform:
          - x86_64-linux
          - aarch64-linux
          - x86_64-darwin
          - arm64-darwin
          - x64-mingw-ucrt

    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: ruby/setup-ruby@v1
        with:
          ruby-version: "3.3"
      - uses: oxidize-rb/actions/cross-gem@v1
        with:
          platform: ${{ matrix.platform }}
          ruby-versions: "3.1,3.2,3.3"
          working-directory: bindings/ruby

      - uses: actions/upload-artifact@v4
        with:
          name: ruby-${{ matrix.platform }}
          path: bindings/ruby/pkg/*.gem

  # Phase 3: Create GitHub Release with all artifacts
  release:
    needs: [build-native, build-python, build-node, build-java, build-ruby]
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - uses: actions/download-artifact@v4
        with:
          path: artifacts
          merge-multiple: true

      - name: List artifacts
        run: find artifacts -type f | head -50

      - name: Create release
        uses: softprops/action-gh-release@v2
        with:
          files: |
            artifacts/**/*
          generate_release_notes: true
```

- [ ] **Step 3: Verify CI YAML is valid**

Run:
```bash
# Install actionlint if not present
# brew install actionlint
actionlint .github/workflows/ci.yml .github/workflows/release.yml 2>&1 || echo "actionlint not installed — verify manually"
```

- [ ] **Step 4: Commit**

```bash
git add .github/
git commit -m "ci: add GitHub Actions for testing and releases

ci.yml runs cargo test/clippy/fmt on every push and PR.
release.yml builds C FFI, Python wheels, Node addons, Java JNI,
and Ruby gems across 5 platforms on v* tag push."
```

---

### Task 12: Update root Cargo.toml and .gitignore

Final housekeeping to make sure the workspace is complete and generated files are ignored.

**Files:**
- Modify: `Cargo.toml`
- Modify: `.gitignore`

**Interfaces:**
- Consumes: All binding crates from Tasks 1–10
- Produces: Clean workspace configuration

- [ ] **Step 1: Verify final workspace members in `Cargo.toml`**

The root `Cargo.toml` should have all binding crates listed:

```toml
[workspace]
members = [
    "crates/*",
    "cli",
    "bindings/c-ffi",
    "bindings/python",
    "bindings/node",
    "bindings/java",
    "bindings/php",
    "bindings/ruby/ext/html2pdf",
    "bindings/swift",
]
resolver = "2"
```

Note: Kotlin and Go are not Rust crates, so they're not workspace members. C# is also not a Rust crate.

- [ ] **Step 2: Update `.gitignore`**

Add entries for generated binding artifacts:

```
/target
*.swp
*.swo
.DS_Store
.superpowers

# Binding build artifacts
bindings/node/*.node
bindings/node/index.js
bindings/node/index.d.ts
bindings/python/target/
bindings/ruby/pkg/
bindings/ruby/tmp/
bindings/ruby/lib/html2pdf/*.so
bindings/ruby/lib/html2pdf/*.bundle
bindings/dotnet/bin/
bindings/dotnet/obj/
bindings/swift/Html2PdfFFI.xcframework/
node_modules/
*.whl
*.gem
```

- [ ] **Step 3: Verify full workspace builds**

Run: `cargo build --workspace`
Expected: All crates compile without errors.

Run: `cargo test --workspace`
Expected: All existing tests plus C FFI tests pass.

- [ ] **Step 4: Commit**

```bash
git add Cargo.toml .gitignore
git commit -m "chore: finalize workspace members and gitignore for bindings"
```
