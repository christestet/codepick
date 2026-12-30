# Builds the preview's Linux packages, on GitHub and on any computer with Docker.
# An old distribution on purpose: what is built here also runs on newer ones.
FROM rust:1.101-bookworm
RUN apt-get update && apt-get install -y --no-install-recommends \
      clang cmake pkg-config python3 desktop-file-utils appstream \
      libsqlite3-dev libfontconfig-dev libfreetype-dev libwayland-dev libx11-xcb-dev \
      libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev \
 && rm -rf /var/lib/apt/lists/*
ARG NFPM=2.49.2
ARG NFPM_SHA_amd64=494554fc9105c0bcea5c5e8e6cb9b4ac155ff5b22f27501c9e9e8d8803ca1c15
ARG NFPM_SHA_arm64=c8fbda66464c76d0dff238ac6edbca5d818c14b333a10611f7dd9a492b7cefde
RUN case $(dpkg --print-architecture) in \
      amd64) name=x86_64 sum=$NFPM_SHA_amd64;; \
      arm64) name=arm64 sum=$NFPM_SHA_arm64;; \
      *) exit 1;; \
    esac \
 && curl -fsSL -o /tmp/nfpm.tar.gz https://github.com/goreleaser/nfpm/releases/download/v$NFPM/nfpm_${NFPM}_Linux_$name.tar.gz \
 && echo "$sum  /tmp/nfpm.tar.gz" | sha256sum -c - \
 && tar -xzf /tmp/nfpm.tar.gz -C /usr/local/bin nfpm && rm /tmp/nfpm.tar.gz
ENV CARGO_TARGET_DIR=/build
WORKDIR /src
