# Rust lint policy

- `[workspace.lints.rust]`: `unsafe_code = "forbid"`,
  `unused_must_use = "deny"`. The gates run clippy with `-D warnings` and
  rustdoc with `RUSTDOCFLAGS=-Dwarnings`.
- `[workspace.lints.clippy]`: `all`, `pedantic` and `nursery` are `deny`;
  `unwrap_used`, `expect_used`, `todo` and `dbg_macro` are `deny`.
- `clippy.toml` sets `max-fn-params-bools = 0` and has no test
  relaxations: `unwrap_used` and `expect_used` stay denied in tests too.
- There are no crate-level or per-site `#[allow]`/`#[expect]` attributes in
  the umbrella crates. `scripts/gates/lint_policy.py` scans `.rs` files,
  ignores comments and literals, and fails when a file gains a suppression;
  `scripts/gates/lint_policy_test.py` proves the ratchet and the
  comment/literal handling. The gate skips the `components`, `plugins` and
  `repl-tools` submodule copies, which have their own policy and gates.

## Removed suppressions

The strict pass removed the four workspace allows (`use_self` 2595 sites,
`missing_const_for_fn` 1190, `must_use_candidate` 536, `unnecessary_wraps`
1 across the five Rust workspaces) and the crate-level and per-site
allow blocks (60-61 lints per client crate, 108 per-site allows across the
tree). `clippy::redundant_clone` has no allow in any workspace.

## Retained allow

`unnecessary_wraps` remains allowed at workspace level in the component
workspaces. The house test convention returns
`Result<(), Box<dyn Error>>` even when a test body cannot fail; changing the
test signatures would be a convention change. Every other suppression is a
new item with a measured reason; do not add a blanket `#[allow]` or
`#[expect]`.

## Commands

```sh
bash scripts/gates/config.sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
RUSTDOCFLAGS="-Dwarnings" cargo doc --workspace --no-deps --locked
cargo test --workspace --locked
```
