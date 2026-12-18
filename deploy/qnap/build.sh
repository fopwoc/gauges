#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
toolchain=$(awk -F '"' '/^channel = / {print $2}' rust-toolchain.toml)
mkdir -p target
docker run --rm -v "$PWD:/work:ro" -v "$PWD/target:/work/target" -w /work -e BUILD_VERSION \
    -e CARGO_HOME=/work/target/qnap-cargo \
    -e CARGO_TARGET_ARMV5TE_UNKNOWN_LINUX_MUSLEABI_LINKER=rust-lld \
    -e CC_armv5te_unknown_linux_musleabi=arm-linux-gnueabi-gcc \
    -e AR_armv5te_unknown_linux_musleabi=arm-linux-gnueabi-ar \
    "rust:$toolchain" bash -ec '
git config --global --add safe.directory /work
rustup target add armv5te-unknown-linux-musleabi
dpkg --add-architecture armel
apt-get update -qq
DEBIAN_FRONTEND=noninteractive apt-get install -y -qq gcc-arm-linux-gnueabi musl-dev:armel >/dev/null
# AWS-LC needs musl declarations even though the cross GCC defaults to glibc.
inc=$(dirname "$(dpkg -L musl-dev:armel | grep /stdio.h$ | head -1)")
export CFLAGS_armv5te_unknown_linux_musleabi="-nostdinc -isystem $inc -isystem $(arm-linux-gnueabi-gcc -print-file-name=include) -idirafter /usr/arm-linux-gnueabi/include -march=armv5te -mfloat-abi=soft"
# Rust ships the libc symbols but omits the libdl compatibility archive.
cp "$(dpkg -L musl-dev:armel | grep /libdl.a$)" "$(rustc --print target-libdir --target armv5te-unknown-linux-musleabi)/self-contained/"
cargo build --locked --release -p gauges-probe --target armv5te-unknown-linux-musleabi
'
