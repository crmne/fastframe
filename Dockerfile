# The image Takt runs this workspace's Linux jobs in (tests, clippy, docs),
# on whichever machine is free. It matches CI: the pinned toolchain from
# rust-toolchain.toml and the Linux headers fastframe-audio needs.
FROM rust:1.100.0-bookworm AS ci

# fastframe-audio: cpal needs ALSA's headers on Linux, and its pipewire
# feature (all features) builds bindings with clang.
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        libasound2-dev libpipewire-0.3-dev clang libclang-dev pkg-config \
    && rm -rf /var/lib/apt/lists/*

RUN rustup component add rustfmt clippy

# Windows cross-checks (`cargo xwin clippy --target x86_64-pc-windows-msvc`),
# so they run on any machine. xwin downloads the MSVC CRT and Windows SDK on
# first use into XWIN_CACHE_DIR, a volume, so later jobs reuse it.
RUN apt-get update \
    && apt-get install -y --no-install-recommends lld llvm \
    && rm -rf /var/lib/apt/lists/* \
    && rustup target add x86_64-pc-windows-msvc \
    && cargo install --locked cargo-xwin --version 0.23.1 \
    && rm -rf /usr/local/cargo/registry
ENV XWIN_CACHE_DIR=/xwin-cache
VOLUME /xwin-cache

WORKDIR /workspace
