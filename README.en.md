# Prospect Intelligence

[Español](README.md) | **English**

[![CI](https://github.com/AsperSTS/rust-prospect-intelligence-engine/actions/workflows/ci.yml/badge.svg)](https://github.com/AsperSTS/rust-prospect-intelligence-engine/actions/workflows/ci.yml)
[![Release macOS & Windows](https://github.com/AsperSTS/rust-prospect-intelligence-engine/actions/workflows/release.yml/badge.svg)](https://github.com/AsperSTS/rust-prospect-intelligence-engine/actions/workflows/release.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

Local tool for finding customers in Mexico. It works for anyone who sells to businesses: pick **industry + area + size** and the app tells you **who to contact today**, prepares the message and reminds you to follow up. It uses INEGI's public business registry (DENUE).

![Prioritized daily list](assets/portfolio/01-today-prioritized-list.png)

## What it does

1. **Choose who you sell to:** industry (restaurants, dentists, workshops, etc.), states and business size.
2. **Get a prioritized list:** every business gets a 0-100 score and the best one to contact today comes first.
3. **Get the message ready:** WhatsApp or email draft with your offer. You review and send it yourself.
4. **Follow up:** pending items, who replied, notes and dates.

Everything runs on your computer. No server, no subscription, and the app never sends messages for you.

## Getting started

1. **Get a DENUE token** (free; your key to query INEGI): [DENUE API](https://www.inegi.org.mx/servicios/api_denue.html). The app asks for it on launch.
2. **Ajustes (Settings) → Mi oferta:** write what you sell, search and pick the industries you sell to (or enter a SCIAN code), the signal type you care about, the minimum score and preferred municipalities.
3. **Pick states and size** of the businesses you want.
4. **Negocios → "Actualizar mi lista":** downloads from DENUE only the industries you chose. At least one industry is required.
5. **Review websites:** the app checks each business's site for signals (no site, no HTTPS, no WhatsApp, no email).
6. **Hoy (Today):** contact the top of the list, mark the result and use **Seguimientos** (Pendientes / Respondieron).
7. **Export to Excel** whenever you need it.

The interface is in Spanish.

## How the score works (Mi oferta)

| Component | Points | What it measures |
|---|---|---|
| Industry | 35 | The business is in one of your chosen industries (same sector, partial) |
| Size | 25 | Its size bracket matches yours; a neighbouring bracket gives 12 |
| Area | 10 | In a preferred municipality (no preference: everyone gets 10) |
| Website signals | 20 | Depends on the pack; "digital" rewards no site, no HTTPS, no WhatsApp, no email |
| New business | 10 | Registered 24 months ago or less (up to 48 months: 5) |

- A business outside your industries is capped at 45.
- Contact data counts toward priority, not toward the score.
- The minimum score (default 40) is set in Ajustes → Mi oferta.
- Rules are auditable: every score lists its reasons.

## Advanced mode

The app opens in simple mode: **Hoy, Seguimientos, Negocios and Ajustes**. Ajustes → Modo avanzado enables operator features: Dashboard, Métricas, Territorios, Oportunidades, Indicadores, Conversaciones, Actualizaciones, saved searches, publication logging, extra daily goals, the Automatización and Web y marketing profiles (separate scores and metrics) and the optional INEGI and Banxico tokens.

## Privacy

- Data, notes and contacts stay on your machine.
- Tokens live in `credentials.env` with `0600` permissions; the SQLite database is also created with `0600`. See [`credentials.env.example`](credentials.env.example).
- The app only queries INEGI and the businesses' own websites. It never sends messages: it opens WhatsApp or your email client and you send manually.

## Platforms

- **macOS (Apple Silicon) & iOS:** native desktop bundle (`Prospect Intelligence.app` / `.dmg` installer) plus iOS entry point (in development); macOS builds are published under [Releases](https://github.com/AsperSTS/rust-prospect-intelligence-engine/releases).
- **Windows (x64):** compiled, tested in CI, and published as a standalone executable under [Releases](https://github.com/AsperSTS/rust-prospect-intelligence-engine/releases) (pending manual testing on real Windows hardware; requires Microsoft Edge WebView2 Runtime, preinstalled on Windows 11).

## Tokens and backup

| Token | Required | Purpose | Where to get it |
|---|---|---|---|
| `DENUE_TOKEN` | Yes | INEGI business directory | [INEGI DENUE API](https://www.inegi.org.mx/servicios/api_denue.html) |
| `INEGI_TOKEN` | Optional (advanced mode) | Economic indicators | [INEGI Indicators API](https://www.inegi.org.mx/servicios/api_indicadores.html) |
| `BANXICO_TOKEN` | Optional (advanced mode) | USD/MXN exchange rate | [Banxico SIE API](https://www.banxico.org.mx/SieAPIRest/service/v1/token) |

Data and backups: `~/Library/Application Support/Prospect Intelligence/`.

**Portable backup:** Ajustes → Tokens y fuentes → "Crear respaldo" saves a `.zip` with the database, templates, settings and tokens (keep it private). On a fresh install, the first screen offers "Cargar respaldo".

## For developers

Rust workspace built with **Dioxus** and **SQLite** (`rusqlite`):

- `crates/core` — domain logic, SQLite storage, DENUE API client, deterministic scoring, and metrics.
- `crates/desktop` — Dioxus Desktop launcher.
- `crates/ui` — shared UI components and views.
- `crates/cli` — CLI utilities and database backups.
- `crates/mobile` — iOS entry point (WIP).
- `config/` — editable scoring rules, web signals, and message templates (`giros.json`, `senales.json`, `templates.toml`). `crates/core/src/catalog.rs` holds the preset industries (~33); their SCIAN codes are still to be verified against INEGI's official catalog.
- `scripts/` — release packagers (`bundle-macos.sh`, `bundle-windows.sh`, `bundle-ios.sh`) and public hygiene checks (`verify-public-hygiene.sh`).
- `legacy/` — archived experimental UI variants (`simple_ui`), excluded from workspace builds.

Never distribute builds made with `--embedded-tokens`: they contain the token.

```sh
# Run in development
cargo run --locked -p prospect-desktop

# Tests, linting, and dependency audit
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cargo deny --offline --locked check
```

## Contributing, security & license

- Guidelines and PR checks: [CONTRIBUTING.md](CONTRIBUTING.md)
- Private vulnerability reporting: [SECURITY.md](SECURITY.md)
- [MIT License](LICENSE) · Third-party notices: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)
