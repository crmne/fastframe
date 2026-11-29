# The image Takt runs this workspace's Linux jobs in (tests, clippy, docs),
# on whichever machine is free. It matches CI: the pinned toolchain from
# rust-toolchain.toml and the Linux headers fastframe-audio needs.
FROM rust:1.98.0-bookworm AS ci

# fastframe-audio: cpal needs ALSA's headers on Linux, and its pipewire
# feature (all features) builds bindings with clang.
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        libasound2-dev libpipewire-0.3-dev clang libclang-dev pkg-config \
    && rm -rf /var/lib/apt/lists/*

RUN rustup component add rustfmt clippy

WORKDIR /workspace
