# Build environment matching Linux Mint 22.x (Ubuntu 24.04 "noble" base),
# so the resulting binary links against the same glibc/GTK versions.
FROM ubuntu:24.04

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
        build-essential pkg-config curl ca-certificates \
        libgtk-3-dev libxdo-dev libayatana-appindicator3-dev \
    && rm -rf /var/lib/apt/lists/*

ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable \
    && rustup component add clippy \
    && chmod -R a+rwX /opt/cargo /opt/rustup

WORKDIR /src
