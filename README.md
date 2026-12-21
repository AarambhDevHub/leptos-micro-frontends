# Aarambh Console: Micro-Frontends with Leptos and Axum

A small admin platform made of **independently built and deployed Leptos apps** that behave like one product.

- One login for every app (HttpOnly cookie issued by an Axum gateway)
- One shared component library and one shared session crate
- Each app has its own state, its own `trunk build`, its own Docker image and its own CI pipeline
- Deploying or rolling back one app never rebuilds, restarts or logs out anything else

Built by **[Aarambh Dev Hub](https://github.com/AarambhDevHub)** as part of the **[Leptos Micro-Frontend course](https://youtu.be/HWajI4oyHd0)**.

[![Rust](https://img.shields.io/badge/Rust-1.89%2B-orange?logo=rust)](https://www.rust-lang.org/)
[![Leptos](https://img.shields.io/badge/Leptos-0.8.23-blue)](https://leptos.dev/)
[![Axum](https://img.shields.io/badge/Axum-0.8.9-blueviolet)](https://github.com/tokio-rs/axum)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

## Courses

- **[Leptos Micro-Frontend Course](https://youtu.be/HWajI4oyHd0)** — the course that accompanies this project.
- **[Leptos Full Course (10 parts)](https://www.youtube.com/playlist?list=PLG9opdFRxgWU)** — the complete Leptos playlist.

```
                       Browser  ->  http://localhost:8080
                                          |
                              +-----------v-----------+
                              |   GATEWAY (Axum)      |   /api/login /api/logout /api/me /api/apps
                              |   auth + registry     |   cookie JWT, CSRF header, role checks
                              |   + reverse proxy     |
                              +---+-----+-----+----+--+
              /                   |     |     |    |      /apps/users/*
        +-----v----+     /apps/orders  /apps/analytics   +----v-----+
        |  SHELL   |         |            |              |  USERS   |
        | (Leptos) |     +---v---+   +----v------+       | (Leptos) |
        +----------+     |ORDERS |   | ANALYTICS |       +----------+
                         |(Leptos)|  |  (Leptos) |
                         +-------+   +-----------+

   compile-time sharing:  crates/ui-kit  crates/session  crates/types
   run-time sharing:      session cookie, /api/me, BroadcastChannel events
```

## What is in the box

| Path | What it is |
|------|------------|
| `gateway/` | Axum 0.8 gateway: login/logout/me, app registry, reverse proxy with role enforcement, WebSocket upgrade passthrough (for Trunk live reload) |
| `shell/` | Leptos CSR: login page, app launcher (built from the registry), 403 and 404 |
| `apps/orders/` | List, search, filter, paginate, create (modal + validation), detail route. Emits `OrderCreated` |
| `apps/analytics/` | Derived state with `Memo`, hand-written SVG bar chart, listens for `OrderCreated` live |
| `apps/users/` | Admin-only screen; shows the "UI check is cosmetic, server check is real" pattern |
| `crates/ui-kit/` | Buttons, cards, table, modal, toasts, header, theme tokens (`assets/theme.css`) |
| `crates/session/` | `/api/me` session, fetch helpers (CSRF header, 401 handling), cross-app events, `<ConsoleLayout>` |
| `crates/types/` | Plain serde types shared by gateway and frontends (no framework deps) |
| `deploy/` | One parameterised Dockerfile for every frontend + nginx template |
| `.github/workflows/` | Path-filtered pipeline per app, plus whole-workspace CI |

## Versions

Latest stable at the time of writing (December 2026): **Leptos 0.8.23**, `leptos_router` 0.8.17, **Axum 0.8.9**, `tower-http` 0.7, `jsonwebtoken` 12, `argon2` 0.6, Trunk 0.22, Rust 1.89+ (edition 2024). Leptos 0.9 was still a release candidate, so the project stays on 0.8. See `Cargo.toml` `[workspace.dependencies]`; every version is declared once.

## Run it (development)

```bash
rustup update stable
rustup target add wasm32-unknown-unknown
cargo install trunk --locked

./scripts/dev.sh          # gateway on :8080, shell on :4100, apps on :4101-4103
```

The first run compiles every frontend once (many minutes on a cold cache; later runs reuse it), then starts the dev servers one at a time and waits for each. On a slow machine set `DEV_TIMEOUT=3600 ./scripts/dev.sh`. If a server dies, the script stops and the Trunk error is the last thing printed. **Ctrl+C stops everything** the script started (each dev server runs in its own process group, so Trunk's Cargo and wasm-bindgen children stop too); a stuck process gets a hard kill after about 5 seconds.

Open **http://localhost:8080** (the gateway), not the Trunk ports. The gateway tunnels WebSocket upgrades (tested), which is what Trunk's live reload needs.

Demo accounts (password `aarambh123`):

| Email | Role | Can open |
|-------|------|----------|
| `admin@aarambh.dev` | Admin | Orders, Analytics, Users |
| `manager@aarambh.dev` | Manager | Orders (can create), Analytics |
| `viewer@aarambh.dev` | Viewer | Orders (read only) |

## Run it (containers)

```bash
cp .env.example .env      # set JWT_SECRET
docker compose up --build
```

Only the gateway publishes a port. Each frontend is a tiny nginx container reachable solely through the gateway.

## Tests

```bash
cargo test --workspace            # gateway integration tests + logic tests in every crate
cargo clippy --workspace --all-targets -- -D warnings
cargo check --target wasm32-unknown-unknown -p shell -p orders -p analytics -p users
```

The gateway tests start a real gateway in front of fake micro-frontends and check: login and cookie flags, CSRF header, tampered cookies, redirects for browsers vs 401 for assets, role enforcement, spoofed `X-User-Role` being overwritten, registry filtering, an app being down without affecting the others, logout, security headers, and a WebSocket tunnel that is refused without a session.

## The demo that proves the claim

1. Log in as `admin@aarambh.dev`. Open Orders, Analytics and Users.
2. Change something visible in Orders (e.g. the page heading), bump `apps/orders/manifest.json` to `1.1.0`.
3. `docker compose up -d --build orders`. Only the Orders container is recreated.
4. Refresh: Orders shows the change, the launcher shows `v1.1.0`, you are **still logged in**, and the other containers' uptime is unchanged (`docker compose ps`).
5. Roll back: `ORDERS_TAG=<previous-sha> docker compose up -d orders`.
6. `docker compose stop analytics`: the nav shows Analytics greyed out, every other app keeps working.
7. Log out in one browser tab; the other tab leaves too (`BroadcastChannel`).
8. Open Analytics in one tab, create an order in Orders in another: the Analytics counter moves.

## Security notes (read before copying this)

- This is a **teaching** auth setup: three seeded users, one shared demo password, no refresh tokens, no rate limiting, no password reset. Use a real identity provider in production.
- The token lives in an `HttpOnly; SameSite=Lax` cookie, so scripts (and every micro-frontend) cannot read it. Set `COOKIE_SECURE=true` behind HTTPS.
- State-changing `/api` calls require the `X-Requested-With: aarambh-console` header (simple CSRF defence on top of SameSite).
- Roles are enforced by the **gateway** (`min_role` in each manifest). The role checks inside apps only improve the UX.
- The gateway strips any client-supplied `X-User-*` headers and sets them itself, so upstream apps may trust them.
- A strict Content-Security-Policy is not set because Trunk emits an inline module loader; add a nonce/hash strategy for production.

## Trade-offs (the honest part)

- **Every app ships its own copy of the Leptos runtime.** Expect each bundle to be a few hundred KB before gzip; `just sizes` shows yours. Release profile uses `opt-level = "z"`, LTO, and `wasm-opt -Oz` via Trunk.
- **Moving between apps is a full page load.** That is the price of true independence. A shell that mounts apps at runtime avoids it but is far more fragile.
- **Shared crates couple the apps at compile time.** A change to `ui-kit` or `session` triggers every app's pipeline (see the `paths:` filters). Independence is at *deploy* level, not at code level. Version the shared crates (semver, a private registry or git tags) to loosen it.
- **When not to do this:** a small team with one release train is better served by one app with good module boundaries.

## Not verified yet

Be explicit about what was and was not exercised when this was generated:

- **Verified:** gateway (unit and integration tests, plus a run of the real binary against stub servers), all pure logic in every crate, `cargo check`/`clippy -D warnings`/`fmt` for the entire workspace on the native target, compose file validation.
- **Not run:** `trunk build` / `wasm32` compilation and the apps in a real browser (the environment this was written in could not install the `wasm32-unknown-unknown` target), and the Docker image builds. Run `cargo check --target wasm32-unknown-unknown ...` and `./scripts/dev.sh` first and fix anything the browser build surfaces. Likely spots: Trunk's behaviour with `public_url` in `trunk serve`, and the Leptos router `base` prop.

## Troubleshooting

| Symptom | Cause and fix |
|---------|---------------|
| `Build failure ... No such file or directory (os error 2)` in an app | Two Trunk processes building the same app. `pkill -f 'trunk serve'; pkill -f 'target/debug/gateway'`, then `./scripts/dev.sh` again. |
| The shell's "Page not found" at `/apps/<name>/` | A link missing `rel="external"` was handled by the shell's router. |
| Clicking an order opens `/1036` | An in-app link was built without the router base; use `path()` in `apps/orders/src/app.rs`. |
| Gateway log `manifest fetch failed ... expected value at line 1` | That app's dev server returned its build-error page instead of `manifest.json`: the app failed to build. Fix the build error first. |

## Connect & Support

- **GitHub:** https://github.com/AarambhDevHub
- **Discord:** https://discord.gg/HDth6PfCnp
- **LinkedIn:** https://www.linkedin.com/in/darshan-vichhi-rust-developer/
- **Support:** https://buymeacoffee.com/aarambhdevhub
- **Donate with Razorpay:** https://razorpay.me/@aarambhdevhub

## License

MIT. See [LICENSE](LICENSE).
