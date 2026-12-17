# Contributing

Thank you for your interest in t-rex. This page describes how to propose a change. The [development guide](docs/development.md) covers building and testing in more detail.

## Reporting bugs and requesting features

Open an issue on GitHub. Include the t-rex version (image tag or commit), the Kubernetes version and the chart version if you run the Helm chart, and the smallest configuration that shows the problem. Remove secrets such as the client secret and the cookie secret before you post anything.

For security problems, do not open a public issue. Follow [SECURITY.md](SECURITY.md) instead.

## Requirements for a change

- **Format the code.** Run `cargo fmt --all` before you push. The workspace uses `rustfmt.toml`.
- **Keep clippy clean.** Run `cargo clippy --workspace --all-targets` and fix every warning. The project keeps zero warnings.
- **Keep the tests passing.** Run the test commands in [development](docs/development.md#tests) before you push. CI runs the same tests on every pull request.
- **Add tests for behavior changes.** A change to the API, the storage or the calendar rules needs a test. A change to a shared `dto` type should also get a doctest when it is a public rule.
- **Keep the API stable.** `/api/v1` is a stable contract. A change that breaks existing clients needs a new version, see [REST API](docs/api.md#stability).
- **Keep the CLI in step.** When an endpoint or a setting changes, update the command line client too, see [development](docs/development.md#working-on-the-cli).
- **Keep the scope small.** One pull request should contain one logical change.
- **Describe the change.** Write a short commit message that says what changed and why.
- **Update the docs.** If a change affects the configuration, the API, the schema or the Helm chart values, update the matching page in this folder and the chart README in the same pull request.
- **Note the change in the changelog.** Add an entry to [changelog](CHANGELOG.md) under a new unreleased heading when the change is visible to users or operators.

## Pull requests

1. Create a branch from `main`.
2. Make the change, with tests and documentation where needed.
3. Open a pull request against `main`.
4. The code owner (see [CODEOWNERS](.github/CODEOWNERS)) reviews the pull request. All required checks must pass before it is merged.

## Licensing

By contributing, you agree that your contribution is released under the [MIT License](LICENSE).
