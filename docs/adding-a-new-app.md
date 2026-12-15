# Adding a new micro-frontend

Example: a `billing` app. Nothing in the shell, gateway code or other apps changes.

1. **Copy** `apps/orders` to `apps/billing` and rename the package in its `Cargo.toml`.
2. **Register the crate** in the root `Cargo.toml` `members`.
3. **Edit three files in the app**
   - `Trunk.toml`: `public_url = "/apps/billing/"` and a free `port` (e.g. 4104).
   - `manifest.json`: `name`, `label`, `icon`, `description`, `version`, `min_role`, `order`. The gateway overwrites `name` and `base_path` from its own config, so they cannot be spoofed.
   - `src/app.rs`: `<ConsoleLayout current="billing">` and `<Router base="/apps/billing">` (drop the router if you only have one page).
4. **Tell the gateway**: add `billing=http://billing:80` to the `APPS` variable (compose) or `http://127.0.0.1:4104` (dev).
5. **Add to compose**: copy the `orders` service, with `APP_DIR: apps/billing` and `BASE_PATH: /apps/billing/`.
6. **Add a workflow**: copy `.github/workflows/orders.yml`, replacing `orders` and `apps/orders`.
7. **Dev script**: add the app name to the loop in `scripts/dev.sh`.

The shell's launcher and every app's header pick the new app up from `/api/apps` automatically.

## Checklist

- [ ] `min_role` set deliberately (it is enforced by the gateway)
- [ ] `public_url`, router `base`, manifest `base_path` and the compose `BASE_PATH` all say `/apps/billing/`
- [ ] Data/API URLs inside the app start with `/apps/billing/`
- [ ] Workflow `paths:` includes `apps/billing/**` and `crates/**`
