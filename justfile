# https://github.com/casey/just   (optional: every recipe is a plain command)

default:
    @just --list

# Run the whole system in development
dev:
    ./scripts/dev.sh

# Native tests for every crate (gateway integration tests included)
test:
    cargo test --workspace

# Format check + clippy + wasm type-check of every frontend
lint:
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo check --target wasm32-unknown-unknown -p shell -p orders -p analytics -p users

# Release-build one frontend, e.g. `just build orders`
build app:
    cd apps/{{app}} && trunk build --release

# Whole system in containers
up:
    docker compose up --build

# Show the compressed size of each built frontend bundle
sizes:
    @for d in shell apps/orders apps/analytics apps/users; do \
      f=$(ls $d/dist/*_bg*.wasm 2>/dev/null | head -1); \
      [ -n "$f" ] && printf "%-16s raw %8s  gzip %8s\n" "$d" "$(wc -c <$f)" "$(gzip -9 -c $f | wc -c)"; \
    done
