# An older glibc, so the result runs on most current distributions.
FROM ubuntu:22.04
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    build-essential ca-certificates curl file pkg-config desktop-file-utils \
    libasound2-dev libpulse-dev libdbus-1-dev libudev-dev \
    libx11-dev libxext-dev libxrandr-dev libxcursor-dev libxi-dev libxss-dev libxfixes-dev \
    libwayland-dev wayland-protocols libxkbcommon-dev \
    libgl1-mesa-dev libgles2-mesa-dev libegl1-mesa-dev \
 && rm -rf /var/lib/apt/lists/*
# SDL looks for sound and display libraries as it starts, so it needs none of them installed.
RUN curl -fsSL -o /tmp/sdl.tar.gz https://github.com/libsdl-org/SDL/releases/download/release-2.32.10/SDL2-2.32.10.tar.gz \
 && echo "5f5993c530f084535c65a6879e9b26ad441169b3e25d789d83287040a9ca5165  /tmp/sdl.tar.gz" | sha256sum -c \
 && mkdir /tmp/sdl && tar xzf /tmp/sdl.tar.gz -C /tmp/sdl --strip-components=1 && cd /tmp/sdl \
 && ./configure --prefix=/usr --libdir=/usr/lib/x86_64-linux-gnu --disable-static \
 && make -j"$(nproc)" && make install && install -Dm644 LICENSE.txt /opt/SDL2-LICENSE.txt && rm -rf /tmp/sdl*
RUN curl -fsSL -o /opt/appimagetool https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
 && echo "ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0  /opt/appimagetool" | sha256sum -c \
 && curl -fsSL -o /opt/runtime https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
 && echo "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d  /opt/runtime" | sha256sum -c \
 && chmod +x /opt/appimagetool
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.93.1 --no-modify-path
