#!/bin/bash
set -euo pipefail

repo_dir="$(cd "$(dirname "$0")/.." && pwd)"
manifest="$repo_dir/rust/Cargo.toml"
build_dir="$repo_dir/ios/build/BlockEngine"
cargo_dir="${CARGO_TARGET_DIR:-$repo_dir/rust/target}"
case "$(uname -m)" in
    arm64) simulator_target=aarch64-apple-ios-sim; simulator_arch=arm64 ;;
    x86_64) simulator_target=x86_64-apple-ios; simulator_arch=x86_64 ;;
esac

export CARGO_TARGET_DIR="$cargo_dir"
mkdir -p "$build_dir/include"
cargo build --locked --manifest-path "$manifest" -p native-bridge --features bindgen
bindings_dir="$(mktemp -d)"
trap 'rm -rf "$bindings_dir"' EXIT
(cd "$repo_dir/rust" && "$cargo_dir/debug/hb-bindgen" generate "$cargo_dir/debug/libnative_bridge.dylib" \
    --language swift --out-dir "$bindings_dir" --no-format --metadata-no-deps)
install -m 644 "$bindings_dir"/*.h "$build_dir/include/"
install -m 644 "$bindings_dir"/*.modulemap "$build_dir/include/module.modulemap"

build_library() {
    local sdk="$1" target="$2" swift_target="$3" sdk_path
    sdk_path="$(xcrun --sdk "$sdk" --show-sdk-path)"
    local output_dir="$build_dir/$sdk"
    mkdir -p "$output_dir"
    IPHONEOS_DEPLOYMENT_TARGET=15.6 SDKROOT="$sdk_path" \
        cargo build --locked --release --manifest-path "$manifest" -p native-bridge --target "$target"
    install -m 644 "$cargo_dir/$target/release/libnative_bridge.a" "$output_dir/"
    xcrun --sdk "$sdk" swiftc -sdk "$sdk_path" -target "$swift_target" \
        -module-name HummingBlocksCore -I "$build_dir/include" \
        -module-cache-path "$build_dir/ModuleCache" -O \
        -emit-module -emit-module-path "$output_dir/HummingBlocksCore.swiftmodule" \
        -emit-library -static -o "$output_dir/libHummingBlocksCore.a" "$bindings_dir"/*.swift
}

case "${1:-all}" in
    all)
        build_library iphonesimulator "$simulator_target" "$simulator_arch-apple-ios15.6-simulator"
        build_library iphoneos aarch64-apple-ios arm64-apple-ios15.6
        ;;
    simulator) build_library iphonesimulator "$simulator_target" "$simulator_arch-apple-ios15.6-simulator" ;;
    device) build_library iphoneos aarch64-apple-ios arm64-apple-ios15.6 ;;
    *) echo "Usage: $0 [all|simulator|device]" >&2; exit 2 ;;
esac
