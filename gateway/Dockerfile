# syntax=docker/dockerfile:1
FROM rust:1-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY gateway gateway
COPY shell shell
COPY apps apps
RUN cargo build --release --locked -p gateway

FROM debian:bookworm-slim
RUN useradd --system --uid 10001 --no-create-home gateway
COPY --from=build /src/target/release/gateway /usr/local/bin/gateway
USER gateway
ENV BIND=0.0.0.0:8080
EXPOSE 8080
HEALTHCHECK --interval=10s --timeout=3s --retries=3 CMD ["gateway", "healthcheck"]
ENTRYPOINT ["gateway"]
