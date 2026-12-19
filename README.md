<picture>
  <source media="(prefers-color-scheme: dark)" srcset="Branding/social/github-social-1280x640.png">
  <img src="Branding/social/github-social-1280x640-dark.png" alt="Corro: assign a task, get verified answers" width="100%">
</picture>

# Corro

**A self-hosted AI agent that does the task, then shows its evidence.**

Give Corro a job in plain language: a shopping list, money to change, a company to check, a taxi ride. It looks everything up in real local sources, checks the numbers against each other, and answers with where each one came from. Claims it cannot back up are labelled as such instead of presented as fact.

Corro is a personal project, built around everyday life in Armenia: it knows local supermarkets, bank exchange rates, taxi fares and the company register.

It started during the TUMO Lab "How to make AI Agents", led by Raffi Hovagimian (Senior Software Engineer and AI Engineer at Meta). It turned out to be a genuinely useful agent, so I kept building and improving it after the lab ended.

<p align="center"><img src="docs/screenshots/home.png" alt="Corro home screen with the mascot sitting on the prompt bar" width="900"></p>

▶ **Commercial (64 s):** [`docs/corro-commercial.mp4`](docs/corro-commercial.mp4)

---

## Every answer, checked

The name comes from **corroborate**: to confirm with more evidence. Corro never answers from memory. The model only plans and writes; every price, rate and fact comes from a tool that read a real source.

<p align="center"><img src="docs/diagrams/question-flow.svg" alt="A question goes to the agent, which checks several sources and returns one verified answer" width="100%"></p>

## What it does

| | |
|---|---|
| **Cheapest groceries.** Paste or photograph a shopping list. Corro prices it at Parma, SAS Market and Yerevan City (about 56,000 products), finds the cheapest single store or the smartest split, and counts the trip. | <img src="docs/screenshots/groceries.png" width="420"> |
| **Best exchange rate near you.** Over 80 banks and exchange points, ranked by what you actually get after the trip, compared with the Central Bank rate, with opening hours and real logos. | <img src="docs/screenshots/exchange.png" width="420"> |
| **Is it healthy?** Nutri-Score, NOVA processing group, fat, sugar and salt levels, ingredients, allergens and additives from Open Food Facts. | <img src="docs/screenshots/food.png" width="420"> |
| **Fair taxi fares.** Yandex Go's published rates on the real route with live traffic, calibrated with real prices, and a deep link that opens the ride. | <img src="docs/screenshots/taxi.png" width="420"> |

Also: company checks in the State Register before you pay, brand reputation from the news, nearest stores, plugins (Yerevan air quality, Yerevan City cart), clarifying questions when something is ambiguous, Research mode for longer answers, read-aloud answers, and English, Russian and Armenian.

## How it is built

<p align="center"><img src="docs/diagrams/architecture.svg" alt="Web app, Rust API with agent, tools, database and scheduler, plus the model, live web, plugins and local sources" width="100%"></p>

- **Web:** Next.js 16 and React 19. Chats, tracked baskets and settings stay in the browser; nothing about the user is stored on the server.
- **API:** one Rust binary (axum, tokio, SQLite), about 60 MB of RAM. It runs the agent loop against an OpenAI-compatible model, every tool, the scrapers and the MCP plugin host.
- **Data:** the agent never scrapes live for prices. Scrapers fill one SQLite file on a schedule, so answers are fast and say when the prices were read.

<p align="center"><img src="docs/diagrams/data-pipeline.svg" alt="Sources feed three refresh schedules into one database, which the matcher and API read" width="100%"></p>

## Control panel

The API serves its own panel at `http://localhost:4000`: live jobs and logs, request and chat analytics, a data browser, and editors for calling any tool or API route. It only works on the machine that runs Corro; it is switched off for tunnelled visitors.

<p align="center"><img src="docs/screenshots/ops-overview.png" alt="Control panel overview with figures, request chart and refresh jobs" width="900"></p>

| | |
|---|---|
| <img src="docs/screenshots/ops-logs.png" alt="Live log in a terminal style"> | <img src="docs/screenshots/ops-tools.png" alt="Tool call with a JSON editor and response viewer"> |

## Run it

Requirements: Rust (stable), Node 22+ with pnpm, and an `important.env` in the repo root. Copy [`important.env.example`](important.env.example) and fill in the keys you have; every feature without a key switches itself off.

```bash
cp important.env.example important.env

# API, scheduler and the optional ngrok tunnel, on http://localhost:4000
cd server
cargo build --release
target/release/corro up

# Website on http://localhost:3000
cd Web
pnpm install
pnpm dev
```

Other commands: `corro serve` (API only), `corro schedule` (jobs only), `corro scrape <parma|sas|yerevancity|rateam|cba|branches|orgbranches>`.

Tests: `cd server && cargo test` (237 tests).

## Documentation

Full technical documentation is in [`docs/`](docs/README.md):

| | |
|---|---|
| [Architecture](docs/architecture.md) | How the pieces fit, the life of a question, and a map of every module in the server and the website |
| [Agent](docs/agent.md) | Model providers, the tool loop, every tool, widgets, plugins and the rules that keep answers honest |
| [Data](docs/data.md) | Sources, refresh jobs, the database schema, product matching, trip, taxi and exchange models |
| [HTTP API](docs/api.md) | Every route, the streaming events and the main result shapes |
| [Configuration](docs/configuration.md) | All environment variables and files |
| [Development](docs/development.md) | Setup, commands, tests, conventions, and how to add a tool, scraper, widget or plugin |
| [Security and privacy](docs/security-and-privacy.md) | What is stored, what leaves the machine, the public gate |
| [Design decisions](docs/design-decisions.md) | Why it is built this way, and the known limits |

Contributing: see [CONTRIBUTING.md](CONTRIBUTING.md).

## Repository

```
Web/        Next.js app: chat, widgets, mascot, plugins
server/     Rust API: agent, tools, scrapers, scheduler, MCP plugins, control panel (server/public)
docs/       documentation, diagrams, screenshots and the commercial
Branding/   social banners used by this README
```

The source code has no comments by convention: names, types and tests carry the intent, and the reasoning lives in `docs/`.

## Public API through ngrok

The API can be published with ngrok's free static domain: set `NGROK_URL=<your-name>.ngrok-free.dev` in `important.env` and `corro up` starts the tunnel, then build the website with `NEXT_PUBLIC_API_URL=https://<your-name>.ngrok-free.dev`. Requests that arrive through a proxy (`X-Forwarded-For`) are treated as public: the control panel, the data explorer (`/api/db/*`), direct tool calls (`/api/tool/*`), plugin start/stop and the Yerevan City login are switched off, chat is rate-limited per visitor (20 messages per 10 minutes), and CORS only allows the origins in `CORS_ORIGIN` (comma-separated; default `http://localhost:3000`). Requests from the local machine keep full access.

## License

Corro is released under the [PolyForm Noncommercial License 1.0.0](LICENSE). You are free to download it, run it, study it and modify it for yourself, and to use it for personal projects, learning, research and education. You may not sell it or use it for commercial purposes.

If you want to use Corro commercially, get in touch first.
