# Changelog

All notable changes to t-rex are listed here, newest first. Each release is also published on the [GitHub releases page](https://github.com/aellwein/t-rex/releases).

## 1.1.2

A maintenance release: the sign-in library is `axum-oidc-auth` 3.0.0, and dependencies are updated.

**Before you upgrade:**

- **Nothing needs to change.** There is no database migration, the settings and the REST API are the same, the command line client does not have to be updated, and nobody has to sign in again.

- **Changed:** the sign-in library `axum-oidc-auth` is updated from 2.1.0 to 3.0.0. `tokio`, `async-trait`, `flate2` and other dependencies are updated.
- **Changed:** the page of a failed sign-in no longer says why in detail. The reason is in the log of the server, as a warning.
- **Fixed:** a sign-in that arrives while the signing keys of the provider are being downloaded waits for them instead of being refused.

## 1.1.1

The browser sessions can be kept in Postgres, and another site can no longer sign a user out.

**Before you upgrade:**

- **Nothing needs to change.** There is no database migration, the REST API is the same, and the command line client does not have to be updated. Nobody has to sign in again, unless you switch the sessions to Postgres.
- **A bookmark of `/auth/logout` no longer works.** Only a `POST` from t-rex itself signs out now.

- **Added:** browser sessions can be kept in Postgres: set `session.store: postgres` in the chart, or `SESSION_STORE=postgres`. A logout then ends the session on the server, and the provider can end sessions through `/auth/backchannel-logout`. It needs the Postgres database, and everybody signs in once more when it is switched on. The default stays the session cookie. See [configuration](docs/configuration.md#sessions).
- **Security:** signing out at `/auth/logout` takes only a `POST` from t-rex itself, so another site cannot sign a user out. A `GET` gets `405 Method Not Allowed`. The web app and the command line client do not use this address.
- **Changed:** the sign-in library `axum-oidc-auth` is updated from 2.0.0 to 2.1.0, and `async-trait` is updated.

## 1.1.0

The sign-in library is `axum-oidc-auth` 2.0.0, the web app loads much faster, and the server image gets smaller.

**Before you upgrade:**

- **Everybody signs in again once in the web app.** The session cookie of an earlier version does not work with this one. The command line client keeps working, because it has its own tokens.
- **With Postgres,** the chart replaces the pods one after the other. While old and new pods serve side by side, the browser can be sent to the sign-in more than once. It ends when the rollout is done.
- **Nothing else needs to change.** There is no database migration, the REST API and the server settings are the same, and the command line client does not have to be updated.

- **Changed:** the sign-in library `axum-oidc-auth` is updated from 1.0.0 to 2.0.0, which replaces its constructors with one builder. The configuration and the behaviour of the sign-in do not change, and neither do the settings of the server. **Everybody signs in again once after the upgrade**: the keys of the session cookie are derived from the host of `APP_URL` as well, so a cookie of 1.0.0 does not work. For the same reason, a change of the host in `APP_URL` signs everybody out. The server now checks all sign-in settings together at the start and names the setting that is wrong, and it reports an `APP_URL` that is not a URL.
- **Changed:** the server sends the web app's files compressed (brotli, or gzip if the browser takes nothing else). The WASM file shrinks from 2.0 MB to about 510 KB on the wire, and the favicon from 133 KB to 48 KB. Each file is compressed once, in the background at start, so no visitor waits for it.
- **Changed:** files with a content hash in their name are cached by the browser for a year (`Cache-Control: private, max-age=31536000, immutable`), so a reload downloads nothing. The index page is revalidated on every visit, so a new release shows up on the next visit. Every file has an `ETag`, and a repeated request gets `304`. The cache control is `private` because the files are served to signed-in users only.
- **Fixed:** the server binary no longer embeds the web app files of earlier builds. `dx` keeps them in its output directory, and a local checkout or a cached build directory had collected dozens of old WASM files of 2 MB each. The build now clears the directory first.
- **Changed:** `wasm-bindgen`, `js-sys`, `web-sys` and `vergen-gitcl` are updated, and the image is built on a newer `muslrust` base image.

## 1.0.12

t-rex is now available in Czech, Korean, Turkish and Ukrainian, the language list of the settings page is sorted, the footer shows the commit of the build, and the sign-in library is `axum-oidc-auth` 1.0.0. The database gets one migration, and the command line client must be updated with the server.

- **Added:** the web app, the settings and the command line client support Czech, Korean, Turkish and Ukrainian (`cs`, `ko`, `tr`, `uk`). Everything in the web app is translated, and `t-rex settings set language` accepts the new codes.
- **Changed:** the language list of the settings page is sorted by the names of the languages. "System" stays on top, then the Latin-script names follow in alphabetical order, then Russian and Ukrainian, then Korean, Japanese and Chinese.
- **Added:** the page footer shows `Project on GitHub | commit abc1234 | version x.y.z`. The first part links to the project, the second to the commit of the build on GitHub, and the labels are translated into all languages of the app. The commit is missing if the server was built outside a git checkout.
- **Added:** `GET /api/v1/version` has the new field `commit`, the full hash of the commit of the build. It is left out if the build knows no commit. Clients that ignore unknown fields, as the API requires, need no change.
- **Fixed:** the month detail of the reports (title, column headers, the empty text and the totals) is translated into Spanish, French, Italian, Japanese, Dutch, Polish, Portuguese, Russian and Chinese. It was shown in English in these languages.
- **Changed:** the sign-in library `axum-oidc-auth` is updated from 0.1.0 to 1.0.0, the first release with a frozen API. t-rex keeps the encrypted cookie as its session, so nothing changes in the configuration. The cookie format is the same, so the sessions that exist should stay valid. If a user is sent to the sign-in again, that is the only effect. The 0.x versions of the library are discontinued.
- **Changed:** the database no longer keeps its own list of language codes (a new migration removes the `CHECK` on `settings.language`; SQLite rebuilds the `settings` table and keeps all rows). The `Language` type is the only list, so a new language needs no migration. The migration runs once at the first start of the new version.
- **Changed:** update the command line client together with the server. An older client cannot read the settings of a user who chose one of the new languages and reports an error.
- **Changed:** `tokio` and `vergen-gitcl` are updated, and the image is built on a newer `muslrust` base image. Renovate replaces Dependabot for the updates of dependencies and tool versions.
- **Changed:** the tests of the holiday import, the command line login, the dates and the command line client are extended. The coverage of the workspace without the web app rises from 88.7 to 95.8 percent.
- **Changed:** the CI runs the tests once, with coverage, in the same job as the checks, so the web app and the dependencies are not built a second time in a separate coverage job. The coverage report now includes the Postgres tests.

Upgrade from 1.0.11 with `helm upgrade`. No values change. Check these first:

- **Database:** the first start of the new version runs the migration. During a rolling update with several replicas, a user who picks a new language on a new replica can get an error from an old replica until the update is finished.
- **Command line client:** install the new `t-rex` together with the server.
- **Sign-in:** after the upgrade, open the page once. The sessions should stay valid, and if you are sent to the sign-in, that is the only effect.

## 1.0.11

The sign-in library is now our own `axum-oidc-auth`, which replaces `axum-oidc-client`. Users sign in again after the upgrade, and the command line client must be updated with the server.

- **Changed:** the browser session is an encrypted cookie that holds the claims of the ID token, and the server stores nothing per session. Everybody signs in again after the upgrade. Sessions now survive a restart.
- **Changed:** a session ends 12 hours after the sign-in. Before, it ended after 12 hours without activity. After the end the user signs in again, which is silent while the provider session lasts. A session cannot be revoked earlier.
- **Changed:** the sign-in takes the path to return to in the query parameter `return_to`, and no longer in `redirect`. Update the command line client together with the server: an older `t-rex login` waits for a code that never comes.
- **Changed:** the redirect URI (`APP_URL`) must use HTTPS, except for `localhost` and other loopback hosts. The session cookie is `Secure` with the `__Host-` prefix when it does.
- **Changed:** the server no longer contacts the provider at startup. It does so at the first sign-in, so the server starts while the provider is down, and a sign-in then fails with `502` until the provider is back.
- **Changed:** a page request without a session is redirected to the sign-in and comes back to the same page afterwards.
- **Fixed:** a trailing slash in `APP_URL` no longer gives the callback address `//auth/callback`.
- **Changed:** dependencies are updated, including `tokio`, `serde`, `rand` and `tracing`. Removing the old sign-in library drops 56 crates from the build, and the command line client no longer depends on `base64`.
- **Changed:** every dependency is pinned to an exact version, and Dependabot raises the pins for the workspace and for the fuzz crate.
- **Fixed:** the release pipeline no longer creates a second, public GitHub release that has only the provenance, as it did for 1.0.10. The provenance is attached to the one release of the tag, with the signed chart and the notes.
- **Changed:** the CI pipeline uses newer versions of the Codecov and install actions.

Upgrade from 1.0.10 with `helm upgrade`. No values change. `COOKIE_SECRET` still needs at least 32 bytes. Check these first:

- **Sign-in:** after the upgrade, sign in once and check that the page you asked for opens. The sessions of the old library are not valid.
- **Command line client:** install the new `t-rex` before you run `t-rex login` against the new server.
- **APP_URL:** the address must be HTTPS unless it is `localhost`.

## 1.0.10

A maintenance release with two changes to check before you upgrade.

- **Changed:** dates and times use the `time` crate instead of `chrono`. Calendar dates are stored as `YYYY-MM-DD` text on both databases.
- **Changed:** holiday imports use another iCalendar parser. Imported holidays should be the same, but check them after the upgrade.
- **Changed:** dependencies are updated, including `tracing`. The build image is updated.

Upgrade from 1.0.9 with `helm upgrade`. No values change. Check these first:

- **PostgreSQL:** the server converts the date columns to text when it starts. This migration cannot be reverted, so back up the database before the upgrade.
- **SQLite:** nothing changes for the database.
- **Holidays:** after an upgrade that imports holidays from a calendar, compare the imported dates with the calendar.

## 1.0.9

A maintenance release. The application behaves as in 1.0.8.

- **Changed:** the sign-in library `axum-oidc-client` is built from its published 0.8.0 release instead of a fork.
- **Changed:** dependencies are updated, including `tokio`, `rustls`, `serde` and `chrono`.
- **Changed:** the CI and release pipelines use newer versions of their GitHub Actions.

Upgrade from 1.0.8 with `helm upgrade`. No values change. Sessions are kept in memory, so users sign in again after the restart.

## 1.0.8

A security release for the browser sign-in.

- **Security:** `axum-oidc-client` is updated to 0.8.0, which brings in `rsa` 0.10.0 and fixes RUSTSEC-2023-0071 (Marvin Attack). The same update hardens the sign-in: it protects the login against cross-site request forgery and checks the ID token returned by the provider.
- **Changed:** dependencies are updated, including `serde_json` and the lock file.
- **Changed:** the CI pipeline uses a newer `taiki-e/install-action`.

Upgrade from 1.0.7 with `helm upgrade`. Check these first:

- `COOKIE_SECRET` (`oidc.cookieSecret`) must have at least 32 bytes. The server does not start with a shorter value.
- `ISSUER` must match the issuer in the provider's discovery document. A trailing `/` is tolerated.
- Users have to sign in again once.
- `/auth/logout` accepts `POST` only.

The session still lasts 12 hours without activity.

## 1.0.7

A maintenance release.

- **Changed:** dependencies are updated.

## 1.0.6

A maintenance release. The application behaves as in 1.0.5.

- **Changed:** dependencies are updated: `url` and `pretty_env_logger` in the server, `vergen-gitcl` in the server build, and `toml` in the command line client.
- **Changed:** the container runtime image is the current distroless static image (Debian 13).
- **Changed:** the CI pipeline uses a newer `taiki-e/install-action`.

Upgrade from 1.0.5 with `helm upgrade`. No values change.

## 1.0.5

A maintenance release. The application behaves as in 1.0.4 apart from the fix below.

- **Fixed:** the colour themes no longer list Nord twice. Nord is offered as Nord Light and Nord Dark, as before.
- **Changed:** dependencies are updated: `rand` in the server, `gloo-net` in the web app, and `clap` and `clap_complete` in the command line client.

Upgrade from 1.0.4 with `helm upgrade`. No values change.

## 1.0.4

A documentation release. The server behaves as in 1.0.3.

- **Changed:** the code is documented: module and item docs in all crates, and examples in the API, configuration and development guides. The examples of the shared `dto` crate run as tests.
- **Changed:** the command line client shows times as `hh:mm`. Its `entry list` is paged (`--limit`, `--offset`, `--all`) and takes `--format` for a table, JSON or a template.
- **Fixed:** the README links the Artifact Hub badge to the repository's package page.

Upgrade from 1.0.3 with `helm upgrade`. No values change.

## 1.0.3

- **Added:** monthly detail view in the reports of the web app.

## 1.0.2

A fix release. The application changes only in how long a browser sign-in lasts.

- **Fixed:** a browser sign-in lasts 12 hours without activity. Before, the session cookie expired after 30 minutes while the server-side session lasted one hour, so open browser tabs were signed out early.

Upgrade from 1.0.1 with `helm upgrade`. No values change. Users who are signed in keep their session until it expires under the new lifetime.

## 1.0.1

A fix release. The application is unchanged from 1.0.0.

- **Fixed:** the Helm chart uses a PNG logo, so Artifact Hub shows the icon.
- **Fixed:** the web app's favicon is the original icon file again.

Upgrade from 1.0.0 with `helm upgrade`. No values change.

## 1.0.0

The first stable release of t-rex, a time recording app.

- **Added:** responsive web app for recording working time per project, absences and daily hours.
- **Added:** command line client `t-rex` with browser sign-in, personal tokens and shell completion.
- **Added:** REST API under `/api/v1` with OpenID Connect sign-in.
- **Added:** SQLite for a single server, or Postgres.
- **Added:** Helm chart and multi-architecture container image (linux/amd64, linux/arm64).

This is the first release, so there are no upgrade notes.
