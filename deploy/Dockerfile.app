# syntax=docker/dockerfile:1
#
# One parameterised Dockerfile builds EVERY micro-frontend (shell + apps).
# Each app still gets its own image, its own tag and its own pipeline:
#
#   docker build -f deploy/Dockerfile.app \
#     --build-arg APP_DIR=apps/orders --build-arg BASE_PATH=/apps/orders/ \
#     -t console-orders .

FROM rust:1-bookworm AS build
ARG TRUNK_VERSION=0.22.2
ARG TRUNK_ARCH=x86_64
ARG APP_DIR
ARG BASE_PATH
RUN test -n "$APP_DIR" && test -n "$BASE_PATH"
RUN rustup target add wasm32-unknown-unknown \
 && curl -fsSL "https://github.com/trunk-rs/trunk/releases/download/v${TRUNK_VERSION}/trunk-${TRUNK_ARCH}-unknown-linux-gnu.tar.gz" \
    | tar -xz -C /usr/local/bin

WORKDIR /src
# The whole workspace is needed so Cargo can resolve every member, but only the
# selected app is compiled.
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY gateway gateway
COPY shell shell
COPY apps apps
# Size-optimise only release builds (dev builds skip wasm-opt: much faster).
RUN cd "${APP_DIR}" \
 && sed -i 's|<link data-trunk rel="rust" />|<link data-trunk rel="rust" data-wasm-opt="z" />|' index.html \
 && trunk build --release --public-url "${BASE_PATH}"

FROM nginx:1.29-alpine
ARG APP_DIR
ARG BASE_PATH
ENV BASE_PATH=${BASE_PATH}
COPY deploy/nginx.conf.template /etc/nginx/templates/default.conf.template
# "/" -> html root, "/apps/orders/" -> html/apps/orders/
COPY --from=build /src/${APP_DIR}/dist /usr/share/nginx/html${BASE_PATH}
HEALTHCHECK --interval=10s --timeout=3s --retries=3 CMD wget -qO- http://127.0.0.1/healthz || exit 1
