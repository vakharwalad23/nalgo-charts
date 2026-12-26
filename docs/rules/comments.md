# Comments

- Code says what. A comment says why: a constraint, a quirk, a measurement, an invariant.
- One line. No block comments, no banners, no dividers.
- No first person.
- Every public item has a `///` line that tells its user what it does.
- No planning words: no phases, steps, milestones, "for now", "later", and no `TODO`.
- Nothing about history. "Added in" and "used to" belong to Git.

Good:
```rust
// A square root is one instruction in WebAssembly, where hypot brings in a wide multiply
```

Bad:
```rust
// We calculate the distance here
```
