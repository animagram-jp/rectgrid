# Development

## Rule

- Follow [ORG_CONTRIBUTING.md](./ORG_CONTRIBUTING.md)

If "ORG_CONTRIBUTING.md" does not exist in the repository root of your working environment, download it by executing the following.

```bash
curl -fsSL -H "Accept: application/vnd.github.raw+json" "https://api.github.com/repos/animagram-jp/.github/contents/.github/CONTRIBUTING.md?ref=main" -o "ORG_CONTRIBUTING.md"
```

---

## Commands

```bash
cargo +nightly fmt # formatting

# lint (warnings are errors in CI)
cargo clippy --all-features --all-targets -- -D warnings

# unit test
cargo test --all-features

# documentation (warnings are errors in CI)
RUSTDOCFLAGS="-D warnings" cargo doc --all-features --no-deps --open
```