# Development

## Requirements

- Rust (stable, edition 2021 and 2024 are both used in the workspace)
- The WASM target for the web app: `rustup target add wasm32-unknown-unknown`
- The Dioxus CLI: `cargo install dioxus-cli`. The server build runs it to build the web app.
- An OpenID Connect provider for signing in (see [running locally](#running-locally))

## Building

```sh
cargo run -p server        # builds and embeds the web app, then starts the server
```

Building the server also builds the web app, so a server build needs `dx` and the WASM target. The web app is rebuilt whenever its sources (`crates/webapp/`, `crates/dto/`) change. To reuse the last build, set `T_REX_SKIP_WEBAPP=1`:

```sh
T_REX_SKIP_WEBAPP=1 cargo run -p server
```

## Tests

```sh
cargo test -p dto                            # DTO and calendar rules
cargo test -p server --no-default-features   # API, store and database tests; no web app build
cargo test -p t-rex-cli                      # CLI unit tests
```

The server tests run against an in-memory SQLite database. Two tests need a real Postgres:

```sh
TEST_POSTGRES_URL=postgres://user:pass@localhost:5432/t_rex_test cargo test -p server -- --ignored
```

The database must be empty: the test creates the tables and adds a row.

## Fuzzing

The decoders of the shared types are fuzzed with [cargo-fuzz](https://rust-fuzz.github.io/book/cargo-fuzz.html). The target is `fuzz/fuzz_targets/decode_dto.rs`. It needs the nightly toolchain and `cargo install cargo-fuzz`:

```sh
cargo +nightly fuzz run decode_dto                          # runs until stopped
cargo +nightly fuzz run decode_dto -- -max_total_time=300   # five minutes
```

The seed inputs in `crates/dto/tests/decode_seeds.rs` run on every `cargo test`, so a decoder that panics on a seed fails CI. A crash found by the fuzzer is saved in `fuzz/artifacts/decode_dto`. Reproduce it with `cargo +nightly fuzz run decode_dto fuzz/artifacts/decode_dto/<file>`, fix the decoder, and add the input to the seeds in `decode_seeds.rs`.

## Dependencies

Every dependency in a `Cargo.toml` is pinned to an exact version, for example `tokio = "=1.54.2"`, so a build does not change by itself. Dependabot opens a pull request for each new version every day, for the workspace, for the fuzz crate (`fuzz/`, a workspace of its own), the GitHub Actions and the Docker image. When you add a dependency, give its latest version with `=`, and commit the `Cargo.lock`. Check for crates that nothing uses with `cargo +nightly udeps --workspace --all-targets`.

## Formatting and lints

The workspace has `rustfmt.toml` (import and module ordering). Before committing:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets
```

Keep clippy at zero warnings.

## Running locally

The server needs an OpenID Connect provider, because it signs users in through it and reads the provider's configuration at the first sign-in. Set `ISSUER`, `CLIENT_ID`, `CLIENT_SECRET`, `COOKIE_SECRET` and `APP_URL` (see [configuration.md](configuration.md)). Register `http://localhost:8080/auth/callback` as the redirect URI at the provider.

Without `DATABASE_URL` the database is a SQLite file at `~/.t-rex/t-rex.db`, created on the first start. Set `T_REX_DB_PATH` to use another file.

Then open `http://localhost:8080`.

## Working on the CLI

The CLI talks to a running server. To try it against a local server:

```sh
cargo run -p t-rex-cli -- --server http://localhost:8080 login
```

When an endpoint or a setting changes, update the CLI too: `crates/cli/src/cli.rs` (the commands) and `crates/cli/src/commands.rs` (the calls). The shared `dto` types make most changes show up as compile errors.

## Changing the API

`/api/v1` is a stable contract (see [api.md](api.md#stability)). Additive changes are fine. Anything that breaks existing clients needs a new version.

When you add a list endpoint, page it with `PageQuery` and return `Page<T>`, like the existing lists.

## Changing the schema

1. Add a migration in `crates/server/src/migration/`, registered in `migration/mod.rs`.
2. Keep it compatible with the previous app version: a rolling update runs both at once.
3. Write the SQL for both SQLite and Postgres, as the baseline does.
4. Run the tests on SQLite, and the ignored Postgres test if the change touches Postgres-specific behaviour.

## Releasing

A release is an annotated tag. Use a SemVer version without a `v` prefix, because Helm chart versions must be SemVer. Name the changelog section for the version first (`## 1.2.3`), and merge it, so the tag contains it. The message of the tag is the text of the GitHub release, so put the notes of the release into it, for example the text of that changelog section:

```sh
git tag -s 1.2.3 -F notes.md
git push origin 1.2.3
```

The job that creates the release fails if the tag is not annotated, because then there are no notes.

The `Release` workflow (`.github/workflows/release.yml`) then:

1. builds the image for `linux/amd64` and `linux/arm64`, each on a runner of its own architecture;
2. publishes one multi-arch image as `ghcr.io/aellwein/t-rex:1.2.3`;
3. sets the chart version and app version to the tag, and the image to the image digest;
4. pushes the chart to `oci://ghcr.io/aellwein/t-rex/t-rex:1.2.3`, signed with GPG;
5. creates a draft GitHub release for the tag, with the message of the tag as the notes, and attaches the signed chart and its provenance. You publish the draft by hand.

The workflow needs these repository secrets: `GPG_PRIVATE_KEY` and `GPG_PASSPHRASE`. The registry is written with the built-in `GITHUB_TOKEN`. The first release creates the packages; set them to public in the package settings if others should pull them without signing in.

A tag that is not SemVer fails the workflow before anything is built.

## Documentation

Every public item and every module has a doc comment. Modules start with `//!`, items with `///`. Write what an item is for and what it guarantees, and say when it fails or panics. Link related items with intra-doc links in rustdoc, such as [`TimeEntry`].

Examples belong in the doc comments of the `dto` crate. They are doctests, so `cargo test` runs them and fails when they drift from the code:

```sh
cargo test -p dto --doc
```

The `server`, `cli` and `webapp` crates are binaries, which do not run doctests. Their behaviour is described in the Markdown docs in this folder, with examples that match the tests.

To build the API documentation and treat broken links and missing docs as errors:

```sh
RUSTDOCFLAGS="-D warnings" cargo doc -p dto --no-deps --open
```

To include private items, for working on the code, add `--document-private-items`.
