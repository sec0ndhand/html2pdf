# Cross-Language Bindings Progress Ledger

Plan: docs/superpowers/plans/2026-07-08-cross-language-bindings.md
Branch: feat/cross-language-bindings
Base: 888b59e

## Tasks
Task 1: complete (commits 888b59e..0738adc, review clean, minor: err_free untested, CString NUL edge case)
Task 2: complete (commits 0738adc..4c7956c, review clean, note: cargo build fails on macOS — use maturin or cargo check)
Task 3: complete (commits 4c7956c..003fbd8, review clean, fixed: tokio->napi spawn_blocking, napi-build MSRV pin)
Task 4: complete (commits 003fbd8..1352bc4, review clean, fixed: or-pattern type mismatch, JByteArray .into_raw())
Task 5: complete (commits 1352bc4..85f4f91, review clean, note: CI needs JDK 21 for Kotlin 2.1.0)
Task 6: complete (commits 85f4f91..fb6bcca, review clean, note: tests unverified locally — no dotnet SDK)
Task 7: complete (commits fb6bcca..4ab6da6, review clean, fixed: Windows Dlopen → platform-split lib loading)
Task 8: complete (commits 4ab6da6..daff687, review clean, note: uncompiled — no PHP SDK, used Binary<u8> instead of unsafe String)
Task 9: complete (commits daff687..7118c2c, review clean, note: uncompiled — system Ruby 2.6 too old, fixed 3 magnus API bugs in brief)
Task 10: complete (commits 7118c2c..2e141bf, review clean, used uniffi 0.32, added "lib" crate-type for cargo-swift)
Task 11: complete (commit f4bb81e, review clean, CI + release workflows, fixed macos-13 → macos-15-intel)
Task 12: complete (commit 3900888, review clean, workspace members + gitignore finalized)
