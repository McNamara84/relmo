# Running under a subpath

All variants run from the same Docker image under different paths, such as `/relmo` and `/relmo-msl`. Dioxus fixes the base path of a release build at compile time (checked with version 0.7.10). Every path would then need its own image. RELMO avoids this as follows:

1. The user interface is built directly with `cargo` and `wasm-bindgen`, not with `dx`. This way, only relative addresses are created (`scripts/build-web.mjs`).
2. `relmo-server` inserts the element `<base href="…">` every time the start page is requested.
3. The Dioxus features `asset` and `router` stay switched off because both create absolute addresses. The guide (`/guide`) and the privacy policy (`/privacy`) are the same page as the form. The user interface compares the address with the base path and decides what it shows.

Both common setups work:

- **The proxy removes the path** (Traefik with `stripprefix`, as with ELMO) and names it in `X-Forwarded-Prefix`. The server needs no setting.
- **The proxy passes the path on**, or there is no proxy. `RELMO_BASE_PATH` then names the path. This setting takes precedence over the header.

`X-Forwarded-Prefix` is only accepted as a simple path. Foreign addresses and special characters lead to the base path `/`.
