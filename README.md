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
- Import from the many websites that publish their recipes in a standard format
- AI import from photos, PDFs and any other website, with Claude, OpenAI or your own [Ollama](https://ollama.com)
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
| `DB_URL` | `cocookies.db` | Path of the SQLite file |
| `IMAGES_DIR` | `images` | Folder of the photos |

The Docker image keeps the database and the photos in `/app/data`, so that volume is all you need to
back up.

### Forgotten passwords

```sh
docker exec cocookies /app/server reset-password ana@example.com
```

It prints a temporary password, unlocks the account and signs it out everywhere. With Docker
Compose, use `docker compose exec cocookies` instead of `docker exec cocookies`.

### AI import

Most recipe websites are read without AI. Only websites with IPv4 can be imported. For photos, PDFs and the rest, choose a service. If you set several, the first one in this table is used.

| Service | Variables |
|---|---|
| Claude | `ANTHROPIC_API_KEY`, and `ANTHROPIC_MODEL` if you do not want `claude-opus-5-6` |
| OpenAI | `OPENAI_API_KEY` and `OPENAI_MODEL`. The model must accept images and structured outputs. With `OPENAI_URL` you can use any service with the same API |
| Ollama 0.5 or later | `OLLAMA_URL`, `OLLAMA_MODEL` (`gemma3:4b`, must accept images) and `OLLAMA_TEXT_MODEL`, a smaller model for PDFs and websites |

On a small server without a graphics card, Claude and OpenAI take seconds and Ollama takes minutes.
Whoever has an account spends from your key: turn off `ALLOW_REGISTRATION` and set a spending limit in
your provider's console.

### Reverse proxy

Behind a reverse proxy, forward the original `Host` header including the port (in nginx,
`proxy_set_header Host $http_host;`), or sign-in requests may be rejected. Allow bodies of 21 MB for
the photos, and responses of up to 20 minutes for the AI import if you use Ollama.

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

The bundled fonts (Bagel Fat One and Figtree) are released under the SIL Open Font License.
