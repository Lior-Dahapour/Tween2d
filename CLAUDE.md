# CLAUDE.md

## Repository overview

Tween2d is a 2D animation runtime written in Rust on Bevy 0.20.

## Development commands

```sh
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo bench -p <crate>      # criterion benchmarks
cargo deny check            # license check (cargo install cargo-deny)
```

A change is done when build, tests and clippy pass and the code is formatted.

## Structure

- `crates/`: library crates. `apps/`: binaries.
- Inside a crate: one folder per area, one topic per file (roughly under 300 lines). A folder's
  `mod.rs` holds only its `//!` line, `mod`s and re-exports, except when the folder splits one
  type across files: then `mod.rs` holds the type itself and its child files hold its parts
  (e.g. `builder/mod.rs` has `SkeletonBuilder`, `bone.rs` and `slot.rs` its methods).
- Unit tests sit next to the code in `#[cfg(test)] mod tests`; whole-frame tests go in the
  crate's `tests/`, benchmarks in `benches/`.

## Code style

Follow the [Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines) (rule ids
`M-...`) and the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/checklist.html).
In particular:

- Every public item has docs: a one-line summary, then `# Errors` / `# Panics` / `# Examples`
  where they apply. Each module starts with a short `//!`.
- Comments are short and say *why*, not what the code does.
- Fallible input returns `Result` with a `thiserror` error type. Broken invariants panic with a
  message. No `unwrap()` outside tests; use `expect("why this cannot fail")`.
- `unsafe` only in a hot path where a benchmark shows it pays: `#[expect(unsafe_code, reason)]`
  on the smallest item, a `// SAFETY:` comment on every block, tests covering it.
- Strong types for ids and units, not bare integers. Short strings are `SmolStr`.
- Plain names: no `Manager`, `Service`, `Factory`, `Helper`.
- Take `&T`, `&mut T` or `T`, not `Arc`, `Rc`, `RefCell` or `Box`. Public types implement
  `Debug`.
- Lint overrides use `#[expect(lint, reason = "...")]`, not `#[allow]`.
- Magic numbers are named constants with a comment saying where the value comes from.
- Dependency versions and lints live in the root `Cargo.toml`; crates use `workspace = true`.
  Features are additive.

## Performance

- Hot paths have criterion benchmarks. Run them before and after a change to a hot path and
  include the numbers in the PR.
- No allocation per frame in a hot path: reuse buffers, reserve capacity up front.
- Hot loops read contiguous `Vec`s of `Copy` structs; no `HashMap`, `Box`, `Rc` or trait objects
  inside them.
- Don't mark components changed (`DerefMut`) unless their value really changes.

## Testing

- Test behavior and properties, not the implementation; never copy the formula under test into
  the test.
- Compare floats with a tolerance, and check against an independent source where one exists.
- Doc examples must compile.

## Licenses

Dependencies and any code or ideas taken from other projects must be under
a permissive license: MIT, MIT-0, Apache-2.0, BSD-2/3-Clause, Zlib, ISC, BSL-1.0, Unicode-3.0,
CC0-1.0, Unlicense or WTFPL (enforced by `cargo deny check`). Copied code keeps its copyright
notice in a `NOTICE` file.
