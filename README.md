# 🦖 t-rex - Time Recordings

[![Artifact Hub](https://img.shields.io/endpoint?url=https://artifacthub.io/badge/repository/t-rex)](https://artifacthub.io/packages/helm/t-rex/t-rex)
[![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/aellwein/t-rex/badge)](https://scorecard.dev/viewer/?uri=github.com/aellwein/t-rex)
[![OpenSSF Best Practices](https://www.bestpractices.dev/projects/18290/badge)](https://www.bestpractices.dev/projects/18290)
[![codecov](https://codecov.io/gh/aellwein/t-rex/graph/badge.svg?token=7CrmavAR5M)](https://codecov.io/gh/aellwein/t-rex)
[![Latest release](https://img.shields.io/github/v/release/aellwein/t-rex)](https://github.com/aellwein/t-rex/releases/latest)

Track the time you spend on projects and your time off (absences), day by day. A responsive web app, a command line client and a REST API share one server.

## Screenshots

| Reports by month, with PDF export          | Holidays, with iCalendar import                      |
| ------------------------------------------ | ---------------------------------------------------- |
| ![Reports](docs/screenshots/reports.png)   | ![Holidays](docs/screenshots/ical_import.png)        |
| **Projects**                               | **Absence kinds**                                    |
| ![Projects](docs/screenshots/projects.png) | ![Absence kinds](docs/screenshots/absence_kinds.png) |
| **Settings and themes**                    |                                                      |
| ![Settings](docs/screenshots/settings.png) |                                                      |

## Layout

| Path             | What it is                                                                                        |
| ---------------- | ------------------------------------------------------------------------------------------------- |
| `crates/dto/`    | Data transfer objects and calendar rules, shared by server and web app (no server dependencies).  |
| `crates/server/` | Axum REST API under `/api/v1`, SQLite or Postgres through SeaORM, OIDC login, serves the web app. |
| `crates/webapp/` | Dioxus WASM client (single page app, responsive).                                                 |
| `crates/cli/`    | Command line client `t-rex` (clap), talks to the REST API.                                        |
| `chart/`         | Helm chart to run the server on Kubernetes.                                                       |
| `docs/`          | Documentation, see below.                                                                         |

## Quick start

You need Rust, the WASM target and the Dioxus CLI, and an OpenID Connect provider to sign in with. See [development.md](docs/development.md).

```sh
rustup target add wasm32-unknown-unknown
cargo install dioxus-cli
ISSUER=... CLIENT_ID=... CLIENT_SECRET=... COOKIE_SECRET=... cargo run -p server
```

Then open `http://localhost:8080`.

## Helm chart

Each release publishes the chart and the image. Install the release with:

```sh
helm install t-rex oci://ghcr.io/aellwein/t-rex/t-rex --version 1.2.3 \
  --set oidc.issuer=https://idp.example.com \
  --set oidc.clientId=... --set oidc.clientSecret=... \
  --set oidc.cookieSecret=... --set oidc.appUrl=https://t-rex.example.com
```

See [chart/README.md](chart/README.md) for the values. Use `oidc.existingSecret` and `database.existingSecret` to keep secrets out of the command line.

## Documentation

The full index is in [docs/README.md](docs/README.md). The main pages:

- [Architecture](docs/architecture.md): how the crates fit together, authentication, storage and the domain rules.
- [REST API](docs/api.md): endpoints, paging and the stable `/api/v1` contract.
- [Command line](docs/cli.md): the `t-rex` client, sign-in, tokens and shell completion.
- [Configuration](docs/configuration.md): environment variables of the server.
- [Changelog](CHANGELOG.md): what changed in each release.
- [Development](docs/development.md): building, tests, formatting and changing the API or schema.

## Contributing and security

- [Contributing](CONTRIBUTING.md): how to report bugs, what a change needs and how to open a pull request.
- [Security policy](SECURITY.md): how to report a vulnerability in private.

## License

MIT. See [LICENSE](LICENSE).
