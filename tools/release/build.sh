#!/usr/bin/env bash
# Builds the program `q` for a Release, for the system this runs on, and prints its SHA-256.
#
#   bash tools/release/build.sh <output folder>
#
# Linux x64 (needs musl-tools) writes q-linux-x64, Windows x64 (Git Bash, MSVC build tools) writes
# q-windows-x64.exe. Both are the exact names that boot/q-boot asks for.
#
# Three things differ from a plain `cargo build --release`:
#   - the folders of the person who builds do not end up in the public program (path remapping);
#   - the Windows program needs no Visual C++ runtime on the user's machine (+crt-static);
#   - the same commit, Rust version and C compiler give the same bytes in any folder, so that CI can confirm
#     a hash (/Brepro). SQLite is C code: on Linux that means the gcc of Ubuntu 24.04.
# The build output goes to CARGO_TARGET_DIR, or to rust/target.
set -euo pipefail

if [ $# -ne 1 ]; then
  echo "usage: bash tools/release/build.sh <output folder>" >&2
  exit 2
fi
root=$(cd "$(dirname "$0")/../.." && pwd)
mkdir -p "$1"
out=$(cd "$1" && pwd)
wanted=$(sed -n 's/^ *rustup default \([0-9.]*\).*/\1/p' "$root/.github/workflows/rust.yml" | head -n 1)
have=$(cd "$root/rust" && rustc --version | cut -d ' ' -f 2)
if [ "$wanted" != "$have" ]; then
  echo "build.sh: a Release is built with Rust $wanted (.github/workflows/rust.yml), this is $have" >&2
  exit 2
fi

flags=()
case "$(uname -s)" in
  Linux)
    target=x86_64-unknown-linux-musl name=q file=q-linux-x64
    native() { printf '%s' "$1"; }
    export CFLAGS_x86_64_unknown_linux_musl=-fno-ident
    ;;
  MINGW* | MSYS* | CYGWIN*)
    target=x86_64-pc-windows-msvc name=q.exe file=q-windows-x64.exe
    native() { cygpath -w "$1"; }
    flags+=(-C target-feature=+crt-static -C link-arg=/Brepro)
    export CFLAGS_x86_64_pc_windows_msvc=/Brepro
    ;;
  *)
    echo "build.sh: Windows x64 and Linux x64 only" >&2
    exit 2
    ;;
esac

# The registry folders must exist before their names are read, also on a machine that never built.
cargo fetch --locked --quiet --manifest-path "$root/rust/Cargo.toml" --target "$target"
# Longest folder last: rustc uses the last match.
cargo_home=${CARGO_HOME:-$HOME/.cargo}
flags+=("--remap-path-prefix=$(native "$cargo_home")=cargo")
for registry in "$cargo_home"/registry/src/*/; do
  if [ -d "$registry" ]; then flags+=("--remap-path-prefix=$(native "${registry%/}")=crates"); fi
done
sysroot=$(rustc --print sysroot)
flags+=("--remap-path-prefix=$sysroot=rust")
# Where the component rust-src is installed, rustc puts its folder in place of this public name.
flags+=("--remap-path-prefix=$(native "$sysroot/lib/rustlib/src/rust")=/rustc/$(rustc -vV | sed -n 's/^commit-hash: //p')")
flags+=("--remap-path-prefix=$(native "$root")=qkit")
joined=$(printf '%s\037' "${flags[@]}")
export CARGO_ENCODED_RUSTFLAGS="${joined%$'\037'}"

target_dir=${CARGO_TARGET_DIR:-$root/rust/target}
cargo build --release --locked --manifest-path "$root/rust/Cargo.toml" -p q --target "$target"
cp "$target_dir/$target/release/$name" "$out/$file"
"$out/$file" version
(cd "$out" && sha256sum "$file" | sed 's/ \*/  /')
