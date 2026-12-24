#!/bin/bash
# build.sh                     the program, quick to build
# build.sh ship                as good as it gets, for a person; the next plain build makes the quick one again
# build.sh <cargo arguments>   test --release, clippy --release --all-targets, ...
# Everything the build needs outside of this folder is found here, so plain `cargo` is not enough:
# the GNU tools, the stand-in for fxc.exe, a target folder without spaces in its path.
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
[ -d "$ROOT/tools/w64devkit" ] || ROOT="${ORBIT_REPO:-$ROOT}"
# Whoever has cloned the repository has neither of these two folders and builds with the tools of Microsoft.
needs() { echo "build.sh is for the computer of the author: $1 is not in the repository. README.md says how to build without it." >&2; exit 1; }
[ -d "$ROOT/tools/w64devkit" ] || needs tools/w64devkit
KIT="$(cygpath -m "$ROOT")/tools/w64devkit/bin"
# Copies of helpers lie in .../gpui/<name>/desktop, each has a target folder of its own.
NAME="$(basename "$(dirname "$HERE")")"
case "$HERE" in */gpui/*/desktop) ;; *) NAME=desktop ;; esac
export CARGO_TARGET_DIR="${ORBIT_TARGET:-C:/Temp/orbit-gpui-$NAME}"
export RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-gnu
export PATH="$ROOT/tools/w64devkit/bin:$PATH"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
# The same linker and flags as .cargo/config.toml of the repository gives: cargo builds everything anew when they change.
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$KIT/gcc.exe"
export CARGO_ENCODED_RUSTFLAGS="-C"$'\x1f'"dlltool=$KIT/dlltool.exe"
# gpui compiles its shaders with fxc.exe of the Windows SDK; the shim does it with d3dcompiler_47.dll.
SHIM=C:/Temp/orbit-gpui-target/shim
export GPUI_FXC_PATH="$SHIM/release/fxc.exe"
[ -x "$GPUI_FXC_PATH" ] || [ -f "$ROOT/reference/gpui-start/fxc-shim/Cargo.toml" ] || needs reference/gpui-start/fxc-shim
[ -x "$GPUI_FXC_PATH" ] || CARGO_TARGET_DIR="$SHIM" cargo build --release --locked --offline --manifest-path "$ROOT/reference/gpui-start/fxc-shim/Cargo.toml" || exit 1
export CARGO_NET_OFFLINE=true
cd "$HERE" || exit 1
# Our own crate is made of 256 pieces, so that a change costs little. Rust would optimise across them once more at the end (thin
# LTO): that took ten of sixteen seconds after a small change, and no frame got faster by it. Only for our crate: gpui stays.
[ $# = 0 ] && set -- rustc --release -- -C lto=off
OWN=profile.release.package.orbit-desktop
[ "$1" = ship ] && set -- build --release --config "$OWN.opt-level=3" --config "$OWN.codegen-units=1" --config "$OWN.incremental=false"
exec cargo "$@"
