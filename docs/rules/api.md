# Public API

- Semantic versioning. All crates and packages of a release carry one version.
- Before 1.0 a breaking change raises the minor version and has an entry in `CHANGELOG.md` that says
  what to change.
- Every public item is documented. `make docs` fails on a missing or broken one.
- Enums and structs that will grow are `#[non_exhaustive]`.
- Only what a user needs is public. Everything else is `pub(crate)`.
- Saved state (drawings, settings) carries a version, and reading an older one keeps working. A field
  that cannot be read falls back to its default; it never loses the rest.

## C ABI
- The ABI has a version number that a host checks on load. A changed or removed export raises it; a new
  export does not.
- Every export accepts a null handle and answers a neutral value. A panic never crosses the boundary.
- Each export's doc comment is its contract: what it reads, what it returns, how long memory it hands
  out stays valid.
