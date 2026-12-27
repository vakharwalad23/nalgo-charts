# Rust

## Errors
- No `unwrap`, `expect`, `panic!`, `todo!` or `unreachable!` outside tests. Input that cannot be read
  is an error value or is ignored by a documented rule.
- One error enum per crate, with `thiserror`. No `anyhow` in a library.
- Indexing that input can push out of bounds uses `get`.

## Types
- Closed sets are enums, matched without a wildcard arm.
- Public types derive `Clone` and `Debug`.
- Prices that leave the chart are `Decimal`. `f64` is for drawing and indicator math only.
- Times are UTC milliseconds in `i64`. Local time exists only in labels and sessions.

## Unsafe
- `unsafe_code` is denied. Only the crate that exports the C ABI allows it, with a `// SAFETY:` comment
  on every block.

## Shape
- One job per module. A file over about 400 lines is split.
- `lib.rs` and `mod.rs` declare and re-export; the work is in submodules.
- Borrow (`&[T]`, `&str`) where a copy is not needed. Reuse buffers on hot paths.
- A new dependency needs a reason a few lines of code cannot answer (`dependencies.md`).
- `cargo fmt` and `cargo clippy -D warnings` pass. Lines have at most 100 characters.
