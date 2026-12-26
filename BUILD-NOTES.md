# RBU compat build

This repository is a copy of [RBU - Rust Bulk Uninstaller](https://github.com/5wi5wi/RBU-Rust-Bulk-Uninstaller)
(0.7.0, MIT / Apache-2.0, by 5wi5wi), rebuilt so the installer no longer refuses
older Windows versions.

What changed from upstream:

- `installer/rbu.iss`: `MinVersion=10.0` -> `MinVersion=6.1sp1`, so Setup no longer stops with
  "This program does not support the version of Windows your computer is running".
  An `x86` architecture branch was added for a 32-bit build.
- `crates/rbu-core/src/update/release.rs`: the update check now reads releases from this
  repository, so an in-app update does not pull the upstream installer back in with its
  Windows 10 minimum.
- `.github/workflows/compat-build.yml` replaces upstream's CI and release workflows.

Nothing else in the program was modified. Everything else is upstream's work.

Floor of the binaries themselves (from their PE import tables): `bcryptprimitives.dll`,
`combase.dll`, `api-ms-win-core-synch-l1-2-0.dll` and `api-ms-win-core-winrt-l1-1-0.dll`
are all Windows 8 or later, so the exe cannot load on Windows 7. Windows 8 and newer
will load it; upstream only tests Windows 10 and 11.

## 32-bit build

Two upstream lines take a reference to a field of a `windows` struct that is
1-byte aligned on 32-bit targets, which rustc rejects with E0793
(`crates/rbu-win32/src/elevation.rs`, `crates/rbu-win32/src/icon.rs`). Both now
copy the field into a local first. Behaviour is identical; it only makes the
i686 build compile.
