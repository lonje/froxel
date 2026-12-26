# 0.10.0 release checklist

Desktop workspaces, a touch Inspector for tablets and phones, Android startup
and Windows launch fixes, and more accurate rendering and sprite exports.
See the [changelog](../CHANGELOG.md).

## Preparation

- [x] No open issues or pull requests on 2026-12-26.
- [x] Version 0.10.0 and build 100099 synced, including the lockfile, Linux
  AppStream metadata and F-Droid release notes.
- [x] Formatting, privacy checks, browser build script tests, bridge protocol
  tests and store script tests passed.

- [x] Rust tests (1,362 passed, 11 ignored), Clippy with warnings denied and
  the wasm32 browser target check passed.

## Draft and publication

- [ ] Sync the WinGet fork and recheck issues and pull requests before dispatch.
- [ ] Verify the draft tag and commit, release notes, assets, SHA256SUMS.txt,
  macOS notarization and Android signing key continuity.
- [ ] Check startup on Android and the touch layout on a phone and tablet.
- [ ] Check Render mode on a Windows PC with a hardware Direct3D 12 adapter.
- [ ] Recheck issues and pull requests before publication.
