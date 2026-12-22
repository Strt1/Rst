# Rst

Rust Android app for the scheduler and memory-locking routine in `main.rs`.
It starts when the user opens the app and can be stopped from its screen. It
does not request Android permissions or start itself after installation.

The GitHub Actions workflow builds an unsigned arm64 APK and publishes it for
`v*` tags. Android requires APKs to be signed before they can be installed;
the release artifact must be signed with a key you control before installation.