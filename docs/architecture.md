# Architecture

## Decisions

| # | Decision | Why |
|---|----------|-----|
| D1 | **Path-based multi-SPA behind one gateway** (`/apps/<name>/`) | The simplest model that gives truly independent deploys. |
| D2 | **CSR with Trunk** for every frontend | Each app is just static files: trivial to build, cache, roll back. |
| D3 | **Axum gateway** for auth, registry and proxy | One origin means cookies, `BroadcastChannel` and CORS are simple. |
| D4 | **Argon2 + JWT in an HttpOnly cookie** | Apps never touch tokens; they ask `/api/me`. |
| D5 | **Static JSON data per app** | Keeps the demo free of databases. Swap `data/*.json` for a real service per app. |
| D6 | **`ui-kit`, `session`, `types` crates** | The shared "common directory", with clear dependency direction. |
| D7 | **Manifest per app, aggregated by the gateway** | Adding an app needs no shell redeploy. |
| D8 | **`BroadcastChannel` for cross-app events** | Same-origin, no server, works across tabs. |

## Dependency direction

```
types   <-  ui-kit  <-  session  <-  shell / orders / analytics / users
types   <-  gateway
```

`types` has no framework dependencies so the gateway and the browser agree on `User`, `Role` and `AppManifest` without sharing UI code.

## Request flow (first visit)

1. Browser requests `/`; the gateway proxies to the shell.
2. The shell loads and `ConsoleLayout` calls `GET /api/me`. It gets `401`, so it goes to `/login?next=/`.
3. The form posts to `/api/login`. The gateway verifies the Argon2 hash and sets the cookie.
4. `ConsoleLayout` loads `GET /api/apps` and draws the navigation.
5. Opening Orders is a normal page load of `/apps/orders/`. The gateway checks the cookie and the manifest's `min_role`, then forwards the request. Without a session, a browser is redirected to login and an asset request gets `401`.
6. Orders loads, `/api/me` answers from the same cookie. No second login.

## Gateway rules

- `/api/*`: handled by the gateway. Mutating methods need the CSRF header.
- `/apps/<name>/*`: session required, role >= manifest `min_role`, then proxied **with the path unchanged**.
- Everything else: the shell (so SPA routes like `/login` work).
- Identity headers (`X-User-Id`, `X-User-Role`) from clients are removed; the gateway sets them for upstreams.
- Manifests are cached for 15 s. A failed refresh keeps the last manifest but marks the app `available: false` (greyed out in the nav). An app that was never reachable is omitted.

## Why paths are not rewritten

Each app is built with `--public-url /apps/<name>/` and serves itself under that prefix (nginx in production, `trunk serve` in development). The same URLs therefore work in dev, behind the gateway and in production, and the Leptos router only needs `base="/apps/<name>"`.

## Independent deploys

- Image per app: `ghcr.io/aarambhdevhub/console-<app>:<git sha>`.
- A workflow per app with `paths:` filters. Shared crates are in every filter, which is the honest coupling cost.
- Rollback: `ORDERS_TAG=<old sha> docker compose up -d orders`.
- Hashed asset filenames are cached for a year; `index.html`, `manifest.json` and `data/*.json` are `no-cache`.

## Swapping the gateway for Caddy or nginx

You can, but you must keep three duties: verify the cookie before `/apps/*`, enforce `min_role`, and strip client-sent `X-User-*` headers. With a generic proxy that means a forward-auth endpoint on the gateway; this project does not ship one.

## Gotcha: the Leptos router hijacks links

`leptos_router` intercepts the click on **every same-origin `<a>`** and navigates client-side. In the shell that means a plain link to `/apps/orders/` is handled by the *shell's* router, which has no such route and shows its 404 page, while the URL bar happily says `/apps/orders/`.

Links that leave the current app must opt out with `rel="external"` so the browser performs a real page load through the gateway. `ui-kit`'s `AppHeader` and the shell's launcher cards do this. Use `<A>` (router link) only for navigation *inside* one app.

## Gotcha: `<A href="/x">` ignores the router base

Inside an app with `<Router base="/apps/orders">`, the router *matches* routes relative to the base, but `<A href="/1036">` is used **literally**: the browser goes to `/1036`, which the gateway hands to the shell (404). Build in-app links with the app's `path()` helper (`path("/1036")` -> `/apps/orders/1036`). Links that leave the base are not intercepted by the router at all (full page load).

## Gotcha: two Trunk processes on one app

Trunk deletes and recreates `dist/.stage` at the start of every build. A leftover `trunk serve` from a previous run, rebuilding the same app while a new one starts, produces `Build failure ... error writing JS loader file to stage dir ... No such file or directory`. `scripts/dev.sh` now refuses to start while the ports are taken. Stop the old run with `pkill -f 'trunk serve'`.

## Login returns you only to pages you may open

When a session ends, any page redirects to `/login?next=<where you were>`. After a *different* user signs in, the shell asks `/api/apps` (already filtered by that user's role) and returns to `next` only if that app is in the list; otherwise it goes to the home page. Result: a Manager who logs out of Analytics and a Viewer who logs in lands on Home, while a Manager logging back in returns to Analytics. The rule is `session::nav::allowed_next` (unit-tested).
