<div align="center">
  <br>
  <img src="./public/logo.svg" width="150" />
  <h1>Cocookies</h1>

![GitHub License](https://img.shields.io/github/license/mariinkys/cocookies)

<h3>A self-hostable recipe manager</h3>

</div>

## Features

- Multiple users, who can share recipes with each other
- Guest access: read shared recipes without an account
- Ingredient quantities that adapt to the number of servings
- Photos, compressed when they are uploaded
- Nutrition facts
- PDF download
- AI import from photos, PDFs and websites, with your own [Ollama](https://ollama.com)
- Spanish and English, light and dark themes

## Self-hosting

```sh
docker compose up -d
```

On ZimaOS or CasaOS, import [Cocookies.yaml](./Cocookies.yaml) as a custom app.

The app is served on port 8080. Create your account and, if nobody else needs one, set
`ALLOW_REGISTRATION=false`.

| Variable | Default | |
|---|---|---|
| `COOKIE_SECURE` | `false` | Set it to `true` when serving over HTTPS |
| `TRUST_PROXY` | `false` | Set it to `true` only behind a reverse proxy you control |
| `GUEST_ACCESS` | `true` | Shared recipes can be read without an account |
| `ALLOW_REGISTRATION` | `true` | New accounts can be created |
| `OLLAMA_URL` | | Address of your Ollama, 0.5 or later. The AI import is hidden without it |
| `OLLAMA_MODEL` | `gemma3:4b` | Must accept images to import photos |
| `DB_URL` | `cocookies.db` | Path of the SQLite file |
| `IMAGES_DIR` | `images` | Folder of the photos |

The Docker image keeps the database and the photos in `/app/data`, so that volume is all you need to
back up.

Behind a reverse proxy, forward the original `Host` header including the port (in nginx,
`proxy_set_header Host $http_host;`), or sign-in requests may be rejected. Allow bodies of 21 MB for
the photos, and responses of up to 5 minutes for the AI import.

### Upgrading from 0.x

Back up the database first. It is migrated on start-up and everybody has to sign in again. There is
now a single image, `ghcr.io/mariinkys/cocookies`, listening on port 8080, instead of separate
backend and frontend images. `JWT_SECRET` and `CORS_ALLOWED_ORIGIN` are no longer used.

The unused `admin@example.com` account that earlier versions created is removed. If you did use it
and never changed its password, change it now: that password is public.

## Development

You need Rust and [cargo-leptos](https://github.com/leptos-rs/cargo-leptos):

```sh
rustup target add wasm32-unknown-unknown
cargo install cargo-leptos --locked
cargo leptos watch
```

The app is served on http://localhost:3000. Run the tests with:

```sh
cargo test -p app --features ssr
cargo test -p server
```

```
app/              everything the server and the browser share
├── src/api.rs        server functions: the only door to the data
├── src/backend/      server only: accounts, recipes, AI import, PDF
├── src/components/   layout, form pieces, cookie drawings
├── src/pages/        one file per page
├── src/i18n.rs       Spanish and English texts
└── src/models.rs     data types and their validation
frontend/         WebAssembly entry point
server/           axum server: routes and security headers
migrations/       SQLite schema
style/            Tailwind theme
```

## About me

Check out my [other projects](https://github.com/mariinkys)

You can also help do this and more projects, [Buy me a Coffee](https://www.buymeacoffee.com/mariinkys)

## Copyright and Licensing

Copyright 2026 © Alex Marín

Released under the terms of the [GPL-3.0](./LICENSE)

The bundled fonts (Bagel Fat One, Figtree and Gelasio) are released under the SIL Open Font License.
