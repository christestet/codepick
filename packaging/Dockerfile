# Builds and tests Codepick, on GitHub and on any computer with Docker.
# An old distribution on purpose: what is built here also runs on newer ones.
FROM debian:12
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
      build-essential clang-16 lld-16 pkg-config ca-certificates curl git gettext locales \
      libgtk-3-dev libjson-glib-dev libsqlite3-dev libdbusmenu-glib-dev \
      python3 python3-gi gir1.2-rsvg-2.0 gir1.2-gdkpixbuf-2.0 librsvg2-common \
      adwaita-icon-theme desktop-file-utils appstream \
      xvfb xauth xdotool dbus dbus-x11 procps libglib2.0-bin \
 && sed -i "s,^# \(en_US.UTF-8\|de_DE.UTF-8\),\1," /etc/locale.gen && locale-gen \
 && ln -s clang-16 /usr/bin/clang && ln -s ld.lld-16 /usr/bin/ld.lld \
 && rm -rf /var/lib/apt/lists/*
ARG RUST=1.98.0
ENV RUSTUP_HOME=/opt/rust CARGO_HOME=/opt/cargo
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain $RUST --no-modify-path
ARG BLOOD=0.0.26
ARG BLOOD_SHA=48d8559540831112ae35d5699db990eec5176566eee8e3ac29505fd34e62c1e6
RUN curl -fsSL -o /tmp/blood.tar.gz https://github.com/anomalyco/blood/releases/download/v$BLOOD/blood-$BLOOD-linux-x86_64.tar.gz \
 && echo "$BLOOD_SHA  /tmp/blood.tar.gz" | sha256sum -c - \
 && mkdir /opt/blood && tar -xzf /tmp/blood.tar.gz -C /opt/blood && rm /tmp/blood.tar.gz \
 && ln -s "$(find /opt/blood -name blood -type f | head -1)" /usr/local/bin/blood
ARG NFPM=2.49.2
ARG NFPM_SHA=494554fc9105c0bcea5c5e8e6cb9b4ac155ff5b22f27501c9e9e8d8803ca1c15
RUN curl -fsSL -o /tmp/nfpm.tar.gz https://github.com/goreleaser/nfpm/releases/download/v$NFPM/nfpm_${NFPM}_Linux_x86_64.tar.gz \
 && echo "$NFPM_SHA  /tmp/nfpm.tar.gz" | sha256sum -c - \
 && tar -xzf /tmp/nfpm.tar.gz -C /usr/local/bin nfpm && rm /tmp/nfpm.tar.gz
ENV PATH=/opt/cargo/bin:$PATH
WORKDIR /src
