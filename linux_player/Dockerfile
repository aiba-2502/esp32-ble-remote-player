# ビルドコンテキストはリポジトリのルート (esp32_player/sound.h を使うため)
FROM rust:1.100-slim-trixie AS dev
RUN apt-get update \
    && apt-get install -y --no-install-recommends libasound2-dev pkg-config \
    && rm -rf /var/lib/apt/lists/* \
    && rustup component add clippy rustfmt
WORKDIR /work/linux_player

FROM dev AS build
COPY esp32_player/sound.h /work/esp32_player/sound.h
COPY linux_player/Cargo.toml linux_player/Cargo.lock ./
COPY linux_player/src ./src
RUN cargo build --release --locked

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends libasound2t64 libasound2-plugins \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /work/linux_player/target/release/linux_player /usr/local/bin/
USER nobody
CMD ["linux_player"]
