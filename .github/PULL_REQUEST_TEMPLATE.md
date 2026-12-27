## Summary
<!-- Briefly describe what this PR changes and why. -->

## Type of Change
- [ ] Bug fix
- [ ] New feature / algorithm improvement
- [ ] Packaging / CI / cross-platform support
- [ ] Documentation

## Verification Checklist
- [ ] `npm --prefix apps/web run build` passes
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes
- [ ] `AETHERCAST_DISABLE_KEYRING=1 cargo test --workspace` passes
- [ ] No API keys, private keys, or secrets committed
