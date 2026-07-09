# Advanced Rendering Progress Ledger

Plan: docs/superpowers/plans/2026-07-09-advanced-rendering.md
Branch: feat/advanced-rendering
Base: 031fd95

## Tasks
Task 1: complete (commits 031fd95..f281d58, review clean)
Task 2: complete (commits f281d58..3b6fca4, review clean)
Task 3: complete (commits 3b6fca4..b257afb, review clean)
Task 4: complete (commits b257afb..a30e4f1, review clean after fix, minor: image dedup, negative-width edge case)
Task 5: complete (commits a30e4f1..5a11d08, review clean)
Task 6: complete (commits 5a11d08..d0c7ed8, review clean)
Task 7: complete (commits d0c7ed8..7860426, review clean, minor: zero-len slice UB edge case in C FFI, 4 bindings unverified e2e due to missing toolchains)

## Final Review
Final whole-branch review: With fixes → fixes applied in d015069 (null-ptr UB, negative width, image dedup, _meta naming)

Remaining minor items (not blocking merge):
- Task 2: border-radius clamping uses simplified `min(w,h)/2` instead of CSS spec's proportional scaling
- Task 4: image data cloned per draw call (could use Arc<[u8]>)
- Task 5: lopdf 0.43 pulls heavy dependency tree (crypto/datetime)
- Task 7: 4 bindings (Java/Kotlin/.NET/Swift) not e2e tested due to missing toolchains
- SVG rasterization uses native pixel dimensions, not layout box size (may be blurry when scaled up)
