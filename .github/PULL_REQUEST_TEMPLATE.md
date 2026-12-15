## Summary

<!-- Briefly explain what this PR changes and why. -->

## Related Issue

<!-- Closes #123 -->

## Type of Change

- [ ] Bug fix (non-breaking change fixing an issue)
- [ ] New feature / enhancement (non-breaking change adding functionality)
- [ ] Performance optimization (include before/after measurements)
- [ ] Security or privacy hardening
- [ ] Documentation / shader / starter plugin

## Verification Checklist

- [ ] `node --check engine/pro-modules.js && node --check engine/launcher-bridge.js && node --check engine/tiktok-clean-engine.user.js` passes
- [ ] `cargo clippy --all-targets -- -D warnings` passes with 0 warnings
- [ ] `cargo test` passes with 0 failures
- [ ] `tokforge.exe --check` and `tokforge.exe --doctor` pass cleanly
- [ ] Zero tampering with TikTok auth, anti-bot (`mssdk`/`passport`/`captcha`), or `/api/commit/*`
- [ ] Zero global `"*"` WebView2 filters and zero telemetry/external beacons
- [ ] All experimental or heavy feature flags remain `OFF` by default
- [ ] Zero personal paths, usernames, secrets, or non-MIT third-party assets included
