# The image Takt runs this workspace's Linux jobs in (tests, clippy, docs),
# on whichever machine is free. It matches CI: the pinned toolchain from
# rust-toolchain.toml and the Linux headers fastframe-audio needs.
FROM rust:1.100.1-bookworm AS ci

# fastframe-audio: cpal needs ALSA's headers on Linux, and its pipewire
# feature (all features) builds bindings with clang.
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        libasound2-dev libpipewire-0.3-dev clang libclang-dev pkg-config \
    && rm -rf /var/lib/apt/lists/*

# The toolchain rust-toolchain.toml pins, with its components, even when
# it is newer than the base image's (a patch release often lands before
# its image does). Jobs mount the workspace over WORKDIR, so the file is
# copied in only to read it here.
COPY rust-toolchain.toml /tmp/toolchain/
RUN cd /tmp/toolchain \
    && rustup toolchain install \
    && rustup target add x86_64-pc-windows-msvc \
    && rm -rf /tmp/toolchain

# Windows cross-checks (`cargo xwin clippy --target x86_64-pc-windows-msvc`),
# so they run on any machine. xwin downloads the MSVC CRT and Windows SDK on
# first use into XWIN_CACHE_DIR, a volume, so later jobs reuse it.
RUN apt-get update \
    && apt-get install -y --no-install-recommends lld llvm \
    && rm -rf /var/lib/apt/lists/* \
    && cargo install --locked cargo-xwin --version 0.23.1 \
    && rm -rf /usr/local/cargo/registry
ENV XWIN_CACHE_DIR=/xwin-cache
VOLUME /xwin-cache

WORKDIR /workspace
