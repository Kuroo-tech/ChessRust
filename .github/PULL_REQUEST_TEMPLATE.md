## Summary

Optional contributor PR targeting `main`. Describe the changes and which canonical task or engineering area they address.

## Classification

- [ ] Engineering simplification / CI / infrastructure
- [ ] Regression fix
- [ ] Canonical task implementation (specify Task ID):
- [ ] Documentation / governance only

## Verification Checklist

- [ ] `python tools/check_spec.py` passed (spec unchanged or updated atomically with owner decision)
- [ ] `git diff --check` and `cargo fmt --all -- --check` passed
- [ ] `cargo clippy --workspace --all-targets --locked -- -D warnings` passed
- [ ] `cargo test --workspace --locked` passed
- [ ] WASM target checks passed (`wasm32-unknown-unknown`)
- [ ] No blocked or unqualified capability is represented as accepted or shipped
- [ ] No secrets, private keys, or credentials included
