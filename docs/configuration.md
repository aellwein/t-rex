# Configuration

The server reads its settings from environment variables. A `.env` file in the working directory is loaded too, if it exists. Keep secrets out of the repository and out of `DATABASE_URL`.

## Server

| Variable            | Required | Default                 | Purpose                                                   |
| ------------------- | -------- | ----------------------- | --------------------------------------------------------- |
| `ISSUER`            | yes      |                         | Base URL of the OpenID Connect provider. The server reads |
|                     |          |                         | its discovery document at the first sign-in.              |
| `CLIENT_ID`         | yes      |                         | Client id registered at the provider.                     |
| `CLIENT_SECRET`     | yes      |                         | Client secret registered at the provider.                 |
| `COOKIE_SECRET`     | yes      |                         | Key that encrypts the session cookie. Use a long random   |
|                     |          |                         | value of at least 32 bytes, and keep it stable across     |
|                     |          |                         | restarts and instances.                                   |
| `APP_URL`           | no       | `http://localhost:8080` | Public address of the app. The login callback is          |
|                     |          |                         | `<APP_URL>/auth/callback`, so it must match the redirect  |
|                     |          |                         | URI registered at the provider.                           |
|                     |          |                         | It must use HTTPS, except for `localhost`.                |
|                     |          |                         | Changing the host signs everybody out: the key of the     |
|                     |          |                         | session cookie is derived from the host as well.          |
| `DATABASE_URL`      | no       | unset                   | `postgres://USER@HOST:PORT/DB` for Postgres, or           |
|                     |          |                         | `sqlite://PATH`. Unset means SQLite at `T_REX_DB_PATH`.   |
| `DATABASE_PASSWORD` | no       | unset                   | Postgres password. Never put it in `DATABASE_URL`: the    |
|                     |          |                         | server refuses that.                                      |
| `T_REX_DB_PATH`     | no       | `~/.t-rex/t-rex.db`     | SQLite file, used when `DATABASE_URL` is not set. The     |
|                     |          |                         | folder is created on first start.                         |
| `SESSION_STORE`     | no       | `cookie`                | `cookie` or `postgres`, see [Sessions](#sessions).        |
| `RUST_LOG`          | no       |                         | Log level, for example `info` or `debug`.                 |

The server listens on `0.0.0.0:8080`. Put a reverse proxy or an ingress in front of it for TLS.

The server will not start without the OIDC settings. It contacts `ISSUER` when a user signs in, and caches the answer. For running it on a laptop, see [development.md](development.md#running-locally).

## Database

- **SQLite** (the default): one file. Fine for one user or a small household, and for a single instance. Keep the file on a persistent disk.
- **Postgres**: set `DATABASE_URL` to the server and database, and `DATABASE_PASSWORD` to the password. The schema is created and migrated at startup, like SQLite.

Changing from one database to the other is not automatic: the data stays in the database it was written to.

Migrations run automatically on every start and are tracked in the `seaql_migrations` table.

## Sessions

A browser sign-in lasts 12 hours. `SESSION_STORE` says where the session is kept:

- **`cookie`** (the default): in the encrypted session cookie. The server stores nothing, and cannot end a session before its time.
- **`postgres`**: in the table `axum_oidc_auth_sessions` of the database of `DATABASE_URL`, which has to be Postgres. The cookie holds only an identifier. The server makes the table at start and removes expired rows.

With `postgres`:

- A logout deletes the session, so a copy of the cookie is useless.
- The provider can end sessions: register `APP_URL` plus `/auth/backchannel-logout` as the back-channel logout URI of the client.
- The server keeps the tokens of the provider, encrypted with a key from `COOKIE_SECRET`, and renews them if the provider issued a refresh token. A session then ends earlier than 12 hours if the provider refuses the renewal, for example because its own session has ended.

Changing the value signs everybody out once. The command line client is not affected.

## Build

These variables affect `cargo build` and `cargo run`, not the running server.

| Variable            | Purpose                                                                                        |
| ------------------- | ---------------------------------------------------------------------------------------------- |
| `T_REX_SKIP_WEBAPP` | Set to any value to skip building the web app and reuse the last build. See                    |
|                     | [development.md](development.md#building).                                                     |

## Examples

A minimal `.env` file for a laptop, with SQLite and the default port:

```sh
ISSUER=https://idp.example.com/realms/home
CLIENT_ID=t-rex
CLIENT_SECRET=change-me
COOKIE_SECRET=replace-with-a-long-random-value
APP_URL=http://localhost:8080
RUST_LOG=info
```

A container with Postgres. The password comes from the environment, not from the URL:

```sh
docker run --rm -p 8080:8080 \
  -e ISSUER=https://idp.example.com/realms/home \
  -e CLIENT_ID=t-rex \
  -e CLIENT_SECRET=change-me \
  -e COOKIE_SECRET=replace-with-a-long-random-value \
  -e APP_URL=https://t-rex.example.com \
  -e DATABASE_URL=postgres://t_rex@db.internal:5432/t_rex \
  -e DATABASE_PASSWORD=change-me \
  ghcr.io/aellwein/t-rex:1.0.2
```

A random `COOKIE_SECRET` with 64 hex digits, for example:

```sh
openssl rand -hex 32
```
