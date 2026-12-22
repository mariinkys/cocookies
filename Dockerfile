FROM docker.io/library/rust:1-trixie AS build
RUN rustup target add wasm32-unknown-unknown \
    && cargo install cargo-leptos --version 0.3.13 --locked
WORKDIR /app
COPY . .
RUN cargo leptos build --release && mkdir /data

FROM gcr.io/distroless/cc-debian13
COPY --from=build /app/target/release/server /app/server
COPY --from=build /app/target/site /app/site
COPY --from=build --chown=100:101 /data /app/data
# Same user as earlier images, so existing volumes stay writable.
USER 100:101
WORKDIR /app
ENV LEPTOS_OUTPUT_NAME=cocookies \
    LEPTOS_SITE_ROOT=/app/site \
    LEPTOS_SITE_ADDR=0.0.0.0:8080 \
    LEPTOS_ENV=PROD \
    DB_URL=/app/data/cocookies.db \
    IMAGES_DIR=/app/data/images
EXPOSE 8080
CMD ["/app/server"]
