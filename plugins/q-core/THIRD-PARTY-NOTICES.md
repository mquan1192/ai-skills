# Third-party notices — q-core plugin

The plugin is licensed under the Apache License 2.0 (`LICENSE` at the repository root, also placed in each plugin zip). Its source contains no third-party material.

The program `q` is not in the plugin: the start files in `boot/` download it from the release of the same version. It is built from `rust/` and contains the Rust standard library, SQLite and the crates named with their versions in `rust/Cargo.lock`, and on Linux musl libc. Their licence texts are in `THIRD-PARTY-LICENSES.txt` next to the program on that release.
