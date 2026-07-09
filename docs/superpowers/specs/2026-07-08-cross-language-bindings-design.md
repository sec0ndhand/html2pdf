# Cross-Language Bindings Design

Create language bindings so the html2pdf Rust library can be consumed from 10 popular languages, with CI/CD to build packages and attach them to GitHub Releases.

## Architecture

Monorepo approach — all bindings live in a `bindings/` directory as workspace members. Each depends on the root `pdf2html` facade crate.

```
html2pdf/
├── crates/              # existing core crates (unchanged)
├── cli/                 # existing CLI (unchanged)
├── src/                 # existing facade crate (unchanged)
├── bindings/
│   ├── c-ffi/           # cdylib crate: C shared library + header
│   ├── python/          # PyO3 + maturin → wheel
│   ├── node/            # napi-rs → npm package (native addon)
│   ├── java/            # JNI (jni-rs) → JAR with native libs
│   ├── dotnet/          # C FFI + Interoptopus → NuGet package
│   ├── go/              # purego wrapper over C FFI → Go module
│   ├── php/             # ext-php-rs → PHP extension
│   ├── ruby/            # magnus + rb-sys → native gem
│   ├── swift/           # UniFFI + cargo-swift → XCFramework
│   └── kotlin/          # JNI (shares Java native lib, Kotlin API)
├── .github/
│   └── workflows/
│       ├── ci.yml       # test on every push/PR
│       └── release.yml  # build all bindings on v* tag push
```

## Binding Tools

| Language | Tool | Produces | Consumer format |
|---|---|---|---|
| C/C++ | `cbindgen` + `cargo-c` | `.so`/`.dylib`/`.dll` + header | Header + shared lib (pkg-config) |
| Python | PyO3 + maturin | Native extension `.so`/`.pyd` | pip wheel |
| Node.js/TS | napi-rs | `.node` addon + TS types | npm package (per-platform optional deps) |
| Java | `jni-rs` | Shared lib in JAR | JAR with bundled natives |
| Kotlin | JNI (shares Java native lib) | Kotlin API wrapper | JAR (same native lib, Kotlin API layer) |
| C#/.NET | C FFI + Interoptopus | Shared lib + generated `.cs` | NuGet package (`.nupkg`) |
| Go | C FFI + `purego` | Go module loading shared lib | `go get` (module with embedded binaries) |
| PHP | `ext-php-rs` | PHP extension `.so` | `php.ini` extension loading |
| Ruby | `magnus` + `rb-sys` | Native gem extension | `gem install` (precompiled gem) |
| Swift | UniFFI + `cargo-swift` | XCFramework | Swift Package Manager |

### Dependency chain

- **Direct Rust dependency:** Python, Node.js, Java, Kotlin, Ruby, PHP each have their own Rust crate that depends on the `pdf2html` facade crate and uses a language-specific bridge tool.
- **C FFI wrappers:** C#, Go, and Swift wrap the C FFI shared library at runtime (via P/Invoke, purego, and UniFFI respectively).
- **C/C++** consumes the shared library and header directly.

## C FFI API

The `bindings/c-ffi` crate produces a `cdylib` with this public interface:

```c
typedef struct Html2PdfOptions Html2PdfOptions;

Html2PdfOptions* html2pdf_options_new(void);
void html2pdf_options_add_font_dir(Html2PdfOptions* opts, const char* path);
void html2pdf_options_free(Html2PdfOptions* opts);

// Returns 0 on success, non-zero on error.
// Success: *out_buf and *out_len are set (free with html2pdf_buf_free).
// Error: *out_err is set (free with html2pdf_err_free).
int32_t html2pdf_convert(
    const char* html,
    const Html2PdfOptions* opts,
    uint8_t** out_buf,
    size_t* out_len,
    char** out_err
);

void html2pdf_buf_free(uint8_t* buf, size_t len);
void html2pdf_err_free(char* err);
```

All higher-level bindings wrap this same semantic: HTML string + optional font dirs in, PDF bytes out, errors as idiomatic exceptions.

## Async Strategy

- **Node.js:** Async by default. napi-rs `#[napi(async)]` runs conversion on a thread pool, returns `Promise<Buffer>`. A sync `convertSync()` is also available.
- **Python:** Synchronous function that releases the GIL during conversion (via PyO3's `allow_threads`). Works with `asyncio.to_thread()` and `concurrent.futures`.
- **All other languages:** Synchronous only. Java, C#, Go, Ruby, PHP, Swift, Kotlin, and C/C++ all have proper threading models — callers wrap in their own async primitives as needed.

## Idiomatic API per Language

Every binding exposes one primary function. Examples:

**Python:**
```python
def convert(html: str, font_dirs: list[str] = []) -> bytes:
    """Raises Html2PdfError on failure."""
```

**Node.js/TypeScript:**
```typescript
export function convert(html: string, options?: { fontDirs?: string[] }): Promise<Buffer>;
export function convertSync(html: string, options?: { fontDirs?: string[] }): Buffer;
```

**Java:**
```java
public class Html2Pdf {
    public static byte[] convert(String html) throws Html2PdfException;
    public static byte[] convert(String html, ConvertOptions options) throws Html2PdfException;
}
```

**C#:**
```csharp
public static class Html2Pdf {
    public static byte[] Convert(string html, ConvertOptions? options = null);
}
```

**Go:**
```go
func Convert(html string, opts ...Option) ([]byte, error)
```

**Ruby:**
```ruby
Html2Pdf.convert(html, font_dirs: []) # => String (binary)
```

**PHP:**
```php
function html2pdf_convert(string $html, array $fontDirs = []): string;
```

**Swift:**
```swift
func convert(html: String, fontDirs: [String] = []) throws -> Data
```

**Kotlin:**
```kotlin
object Html2Pdf {
    fun convert(html: String, options: ConvertOptions = ConvertOptions()): ByteArray
}
```

## CI/CD

### ci.yml (every push/PR)

- `cargo test --workspace` + `cargo clippy`
- Linux only for fast feedback

### release.yml (on `v*` tag push)

**Phase 1 — Build native libraries** across 5 platform targets:

| Target | Runner | Method |
|---|---|---|
| `x86_64-unknown-linux-gnu` | `ubuntu-latest` | Native |
| `aarch64-unknown-linux-gnu` | `ubuntu-latest` | `cross` (Docker + QEMU) |
| `x86_64-apple-darwin` | `macos-13` | Native |
| `aarch64-apple-darwin` | `macos-14` | Native (Apple Silicon) |
| `x86_64-pc-windows-msvc` | `windows-latest` | Native |

**Phase 2 — Build language packages** (depends on Phase 1):

| Language | Build tool | Notes |
|---|---|---|
| Python | `PyO3/maturin-action` | Builds wheels per platform |
| Node.js | napi-rs CLI | Per-platform `.node` addons |
| Java/Kotlin | `jni-rs` + JAR assembly | JNI lib per platform, assembled into JAR |
| C#/.NET | Interoptopus + `dotnet pack` | Native libs in `runtimes/{rid}/native/` |
| Ruby | `oxidize-rb/actions/cross-gem` | Cross-compiles gems from Ubuntu |
| PHP | `ext-php-rs` | Per platform × PHP version (8.1–8.4) |
| Swift | `cargo-swift` | XCFramework on macOS runner |
| Go | Native build | Shared libs embedded in Go module |
| C/C++ | `cargo-c` | Shared lib + header + pkg-config |

**Phase 3 — Create GitHub Release** (depends on Phase 2):

- `softprops/action-gh-release` creates the release from the tag
- All packages attached as release artifacts
- Auto-generated changelog from commits

### Release workflow

1. Bump version in `Cargo.toml`
2. `git commit -am "release: v0.x.0"`
3. `git tag v0.x.0 && git push --tags`
4. CI builds all packages, creates GitHub Release with artifacts

## Publishing (deferred)

Registry publishing is not part of this initial implementation. Packages are built and attached to GitHub Releases only. When ready to publish:

- Verify package name availability on each registry
- Add API tokens as GitHub Secrets
- Add publish steps to `release.yml`

Target registries (names TBD, pending availability check):

| Registry | Tentative name |
|---|---|
| PyPI | `html2pdf` |
| npm | `@html2pdf/core` |
| Maven Central | `com.html2pdf:html2pdf` |
| NuGet | `Html2Pdf` |
| RubyGems | `html2pdf` |
| Go modules | `github.com/sec0ndhand/html2pdf/bindings/go` |
| PECL/Packagist | `html2pdf` |
| Swift PM | `html2pdf` |
| crates.io | `html2pdf` |
