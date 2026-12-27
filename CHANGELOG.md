# Changelog

## [1.1.2](https://github.com/coko7/watari/compare/watari-v1.1.1...watari-v1.1.2) (2026-12-27)


### Bug Fixes

* improve navigation and home diagram on mobile ([#19](https://github.com/coko7/watari/issues/19)) ([b5b61af](https://github.com/coko7/watari/commit/b5b61af0e10facb2fd32034fd3a97197d0a7e379))

## [1.1.1](https://github.com/coko7/watari/compare/watari-v1.1.0...watari-v1.1.1) (2026-12-26)


### Bug Fixes

* **auth:** delete expired sessions at each login ([90616b6](https://github.com/coko7/watari/commit/90616b618027b5eba61d121370dd3b66cda42ccf))
* **auth:** keep logins working after the provider rotates its signing keys ([90616b6](https://github.com/coko7/watari/commit/90616b618027b5eba61d121370dd3b66cda42ccf))
* **auth:** make logout reach the provider's logout page ([90616b6](https://github.com/coko7/watari/commit/90616b618027b5eba61d121370dd3b66cda42ccf))
* **auth:** remove the token refresh that could log users out ([90616b6](https://github.com/coko7/watari/commit/90616b618027b5eba61d121370dd3b66cda42ccf))
* **crypto:** keep encrypted links working by removing the PBKDF2_ITERATIONS setting ([90616b6](https://github.com/coko7/watari/commit/90616b618027b5eba61d121370dd3b66cda42ccf))
* **dashboard:** report database errors instead of showing an empty list ([90616b6](https://github.com/coko7/watari/commit/90616b618027b5eba61d121370dd3b66cda42ccf))
* **dashboard:** stop "Load more" from skipping items ([90616b6](https://github.com/coko7/watari/commit/90616b618027b5eba61d121370dd3b66cda42ccf))
* **decrypt:** block access to internal addresses (SSRF) ([90616b6](https://github.com/coko7/watari/commit/90616b618027b5eba61d121370dd3b66cda42ccf))
* **decrypt:** show the right error for links to another server ([90616b6](https://github.com/coko7/watari/commit/90616b618027b5eba61d121370dd3b66cda42ccf))
* **decrypt:** stream files and rate limit downloads ([90616b6](https://github.com/coko7/watari/commit/90616b618027b5eba61d121370dd3b66cda42ccf))
* **docker:** finish running uploads before shutdown ([90616b6](https://github.com/coko7/watari/commit/90616b618027b5eba61d121370dd3b66cda42ccf))
* **docker:** set the public url in the example rustypaste config ([90616b6](https://github.com/coko7/watari/commit/90616b618027b5eba61d121370dd3b66cda42ccf))
* **docker:** use the same token variable name in all example files ([90616b6](https://github.com/coko7/watari/commit/90616b618027b5eba61d121370dd3b66cda42ccf))
* **ratelimit:** count requests per client IP instead of for everyone together ([90616b6](https://github.com/coko7/watari/commit/90616b618027b5eba61d121370dd3b66cda42ccf))
* run the container unprivileged and clear cookies properly ([#17](https://github.com/coko7/watari/issues/17)) ([147f0eb](https://github.com/coko7/watari/commit/147f0eb898a749314c0734f78c31510f6e21904c))
* **ui:** show upload, paste and shorten errors ([90616b6](https://github.com/coko7/watari/commit/90616b618027b5eba61d121370dd3b66cda42ccf))

## [1.1.0](https://github.com/coko7/watari/compare/watari-v1.0.0...watari-v1.1.0) (2026-11-16)


### Features

* **auth:** make Home page public, keep app pages behind SSO ([#12](https://github.com/coko7/watari/issues/12)) ([81680d8](https://github.com/coko7/watari/commit/81680d80d81291ba44b8c053f958a329734e19c5))
* **dashboard:** split into sections per kind, show friendly dates ([#10](https://github.com/coko7/watari/issues/10)) ([cc7b4ff](https://github.com/coko7/watari/commit/cc7b4ffcd6dcecf7c65e573db8ae998f855626f1))
* **decrypt:** add Decrypt tab and explain sharing protected content ([#11](https://github.com/coko7/watari/issues/11)) ([0a888a5](https://github.com/coko7/watari/commit/0a888a5a811138d845dbf7a7a7503b7850ec3479))
* **paste:** drop filename field, only the content matters ([#8](https://github.com/coko7/watari/issues/8)) ([ce822cb](https://github.com/coko7/watari/commit/ce822cb9d20804617381a142947478a05998dfe1))
* **ui:** add Home page with overview and architecture diagram ([#9](https://github.com/coko7/watari/issues/9)) ([bffe15a](https://github.com/coko7/watari/commit/bffe15a1be182296064b5aa93a07c1da6497bda5))


### Bug Fixes

* **dashboard:** allow deleting expired and consumed one-shot pastes ([#6](https://github.com/coko7/watari/issues/6)) ([38be52c](https://github.com/coko7/watari/commit/38be52c7ef3061239daf07ebf1ead1ac7a63abc4))

## [1.0.0](https://github.com/coko7/watari/compare/watari-v0.5.0...watari-v1.0.0) (2026-08-18)


### ⚠ BREAKING CHANGES

* **oidc:** the groups scope is no longer requested by default. Set OIDC_GROUPS_SCOPE=groups to restore previous behavior.

### Features

* **oidc:** make groups scope configurable ([c051ee2](https://github.com/coko7/watari/commit/c051ee2d550b713396ab08d4d0d49ca44d33335a))

## [0.5.0](https://github.com/coko7/watari/compare/watari-v0.4.0...watari-v0.5.0) (2026-07-06)


### Features

* **ui:** redesign layout with sidebar navigation and dark mode ([fc24101](https://github.com/coko7/watari/commit/fc24101cfa0d2e5fb35e4d09f71fd2e85026ec0e))

## [0.4.0](https://github.com/coko7/watari/compare/watari-v0.3.0...watari-v0.4.0) (2026-07-06)


### Features

* **upload:** add drag-and-drop file upload with size display ([7449a43](https://github.com/coko7/watari/commit/7449a43b9d5cd89622c40425bc400add3f364ce2))

## [0.3.0](https://github.com/coko7/watari/compare/watari-v0.2.0...watari-v0.3.0) (2026-07-06)


### Features

* implement KyoSabi per kyosabi.md spec ([b7adf2d](https://github.com/coko7/watari/commit/b7adf2d2b2aa7e859b9817fbb039f49a87418e2c))
* **oidc:** support Zitadel and other multi-audience OIDC providers ([2328727](https://github.com/coko7/watari/commit/2328727d3c8ef046916a1094d7741e6d2e6cf556))


### Bug Fixes

* **db:** handle relative paths in sqlite connection ([5806790](https://github.com/coko7/watari/commit/58067903e9dfbf8a49f0dd21428debefbec1db39))

## v0.2.0

Project renamed from **KyoSabi** to **Watari**. No functional changes to the app itself — this release is naming, docs, and CI groundwork.

### Changed

- 🏷️ **Renamed KyoSabi → Watari**, throughout the crate, Docker service/volume names, and all docs/comments (`kyosabi.md` → `watari.md`).
- 📄 README rewrite: project description, badges (crates.io, license, top-language, CI), and WIP disclaimer.
- 🎨 HTML templates reformatted to consistent 2-space indentation.

### CI

- ✅ Added GitHub Actions pipeline (`rust.yml`): build + test, clippy lints, and `cargo fmt --check` on push/PR to `main`.

## v0.1.0

Initial release. Web GUI frontend for [rustypaste](https://github.com/orhun/rustypaste), adding SSO, per-group access control, and optional client-side encryption on top of rustypaste's bearer-token-only API.

### Features

- 🔐 **OpenID Connect SSO** — login flow (PKCE + state/nonce), silent token refresh, tested against Zitadel and other multi-audience OIDC providers.
- 🗂️ **Per-group token mapping** — `token-bindings.yaml` maps OIDC groups to rustypaste tokens/permissions; first matching rule wins. Admin status derived from the `delete` permission.
- 🔒 **Client-side encryption** — optional password-based AES-GCM (WebCrypto) encryption; plaintext/password never reach the server.
- 📋 Dashboard, upload, paste, and shorten-URL pages (HTMX + Askama).
- 🗑️ Paste management: paginated listing, delete via `/api/pastes/{id}`.
- 🛡️ Admin token-bindings viewer.
- 🌐 Public, SSRF-guarded decrypt endpoint for sharing encrypted links.
- ⚙️ CSRF protection, static CSP headers, and rate limiting on all mutating routes.
- 🗄️ SQLite-backed sessions and upload log, migrations run automatically at startup.
- 🐳 Docker Compose deployment path.
