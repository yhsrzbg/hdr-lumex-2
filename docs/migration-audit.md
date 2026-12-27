# Source migration audit

This repository is prepared as a source-only Git migration. Its history is a single `main` branch with no tags. Historical CI evidence files, private run references, builder temporary paths, and private build artifacts are excluded from the migrated history.

The migration preserves the application source, workflow, licensing files, and all other tracked content. The history rewrite removes only historical verification/privacy material and local build evidence; `docs/verification.md` is restored as a sanitized current report. The application remains source-only: prebuilt packages are not approved for public distribution.

The application and its distribution limits are documented in [README.md](../README.md), [packaging.md](packaging.md), and [verification.md](verification.md). Third-party notices remain included. Seven Rust crate MIT notices still have incomplete upstream copyright attribution; see [licenses.md](licenses.md). Apple SDK derived bindings and physical GPU/signing validation also retain the limits described in the verification report.
