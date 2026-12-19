# Development

## Quick start

Requirements: Rust (stable), Node 22 or newer with pnpm, and optionally `ngrok` for a public tunnel.

```bash
cp important.env.example important.env      # fill in what you have; all lines are optional

# API, scheduler (and the ngrok tunnel if NGROK_URL is set): http://localhost:4000
cd server
cargo build --release
target/release/corro up

# Website: http://localhost:3000   (second terminal)
cd Web
pnpm install
pnpm dev
```

On the first start the database is empty. The scheduler fills it: exchange rates and the Central Bank rate within seconds, the three catalogue crawls over the following minutes to half an hour (watch them live in the control panel at <http://localhost:4000>, tab Jobs). To fill it faster by hand, run `target/release/corro scrape rateam`, `corro scrape cba`, then the store scrapers.

Without any key the app still runs: the model defaults to the free NIM gateway, and web search, traffic, read-aloud and the taxi price API stay off.

## Commands

### Server (`server/`)

| Command | Does |
|---|---|
| `cargo build --release` | Optimised binary at `target/release/corro` |
| `corro up` | API + scheduler + optional ngrok tunnel |
| `corro serve` | API only (no scheduler: "Scheduler off" in the panel) |
| `corro schedule` | Jobs only |
| `corro scrape <name> [category-slug ...]` | Run one scraper once; names: `parma`, `sas`, `yerevancity`, `rateam`, `cba`, `branches`, `orgbranches` |
| `cargo test` | The test suite (237 tests, a few seconds once compiled) |
| `cargo run -- serve` | Run from source during development |

Rebuild and restart the server after changing Rust code or `server/public`; the control panel is served from disk, so a browser refresh is enough for panel-only changes.

### Website (`Web/`)

| Command | Does |
|---|---|
| `pnpm dev` | Dev server with hot reload |
| `pnpm build`, `pnpm start` | Production build and server |
| `pnpm lint` | ESLint (Next.js config) |
| `npx tsc --noEmit` | Type check |

## Tests

Tests sit beside the code in `#[cfg(test)]` modules and use saved fixtures and fakes instead of live services: scrapers are tested against saved pages in [server/tests/fixtures](../server/tests/fixtures), and model calls and external services are faked. Areas covered include unit parsing, matching and the basket planner, exchange ranking, the taxi model, the agent loop and its event order, the public gate, the router, plugin host behaviour and job scheduling rules.

One test (`freetext` benchmark) is ignored by default because it needs a real database: set `CORRO_BENCH_DB` and `CORRO_BENCH_OUT` and run it with `cargo test -- --ignored`.

The website has no test runner; it is verified by `tsc`, `eslint` and use in a browser.

## Conventions

- **No comments in code.** Express intent with names, types and tests; put reasoning in `docs/`. Doc comments (`///`) are not used either.
- **Match the surrounding style.** The Rust code is not run through `rustfmt` as a whole, so do not reformat files you did not change.
- **No unwrap on external data.** Scrapers keep what they have and continue when a page fails. Tools return `{error}` or `{ok: false, reason}`; they do not panic or throw.
- **Be polite to sources.** One request per second per host, a descriptive user agent, respect `robots.txt`.
- **Never log user text.** Log tool names, timings and errors only.
- **Honest numbers.** A tool result either carries its source and time or it says it could not check. See [agent.md](agent.md#honesty-rules).
- **Web design.** One design system lives in `globals.css` and `components/cards/kit.tsx`: white surfaces, hairline borders, no gradients, no pills for status (status is a coloured word), real logos instead of drawn look-alikes, secondary text at 13 px or larger. Copy must exist in English, Russian and Armenian ([i18n.ts](../Web/src/lib/i18n.ts)).

## Extending Corro

### Add an agent tool

1. **Logic.** Put the work in its own module under `server/src` (or an existing one) as an `async fn` returning `serde_json::Value`. Return `{"error": ...}` for bad input.
2. **Schema.** Add a `function_def(...)` entry to `TOOL_DEFS` in [agent/tools.rs](../server/src/agent/tools.rs) with a short description and a JSON-schema for the arguments. Short schemas matter: they are sent on every model round.
3. **Dispatch.** Add the tool's arm to `run_tool_with` in the same file.
4. **Model view.** Add an arm to `for_model` that returns a compact copy of the result. The browser still receives the full result; the model only needs the facts.
5. **Prompt.** Mention the tool in the TOOLS section of `SYSTEM_PROMPT` in [agent/agent.rs](../server/src/agent/agent.rs) and say when to use it.
6. **Widget (optional).** Add an entry to `WIDGET_SOURCES` (widget id and the tools that feed it), create the component in `Web/src/components/widgets` or `cards`, and register it in `widgets/index.tsx`.
7. **Labels.** Add the step label for the tool name in `steps` in [i18n.ts](../Web/src/lib/i18n.ts) for all three languages, and, if it reads from a distinct source, teach [sources.ts](../Web/src/lib/sources.ts) its origin.
8. **Tests.** Test the logic, the argument cleaning and the model view. Check `GET /api/tools` lists it and call it from the control panel's Tools page.

### Add a scraper

1. Create `server/src/scrapers/<name>.rs` with `pub async fn run(db: &Db, args: Option<Vec<String>>) -> anyhow::Result<Value>`. Use the polite client in [http.rs](../server/src/http.rs) and write rows with the existing upsert helpers in [db.rs](../server/src/db.rs).
2. Export it in [scrapers/mod.rs](../server/src/scrapers/mod.rs) and add its arm to `run_scraper` in [jobs.rs](../server/src/jobs.rs).
3. Add a `JobSpec` to `JOBS` (name, label, cadence, lane, and a `fallback_sql` that returns the newest `scraped_at`). Put heavy catalogue crawls in the `stores` lane.
4. If you need a new table, add it to `SCHEMA` in `db.rs`, plus a small migration when altering an existing table.
5. Save a real page or response under `server/tests/fixtures` and test the parser against it. Check `robots.txt` first and record the decision in [design-decisions.md](design-decisions.md).
6. If the new rows should be matchable, make sure product names go through [units.rs](../server/src/units.rs) so unit prices are computed.

### Add a plugin (MCP server)

Add a `PluginSpec` to `REGISTRY` in [plugins/host.rs](../server/src/plugins/host.rs): an id, a tool prefix, the command with an **exact pinned version**, a short prompt that tells the model how to use the tools, and a list of tools to hide from the model (login tools, for example). Add a catalogue entry in [plugins.ts](../Web/src/lib/plugins.ts) and widget rules in [pluginWidgets.ts](../Web/src/lib/pluginWidgets.ts). Review the package's licence and permissions first: plugins run as local processes.

### Add a language

Strings are in [i18n.ts](../Web/src/lib/i18n.ts); the sources panel copy is in [sourcesCopy.ts](../Web/src/lib/sourcesCopy.ts). A flag image goes in `Web/public/flags`. The model answers in the user's language by itself, so the server needs no change.

## The control panel

<p align="center"><img src="screenshots/ops-overview.png" alt="Control panel overview" width="900"></p>

`http://localhost:4000` serves a small panel from `server/public` (plain files, no build step):

| Page | Use |
|---|---|
| Overview | Status, requests per minute, latency, chats, errors, data freshness, services, busiest tools |
| Jobs | Live job state, next run, run history, Run now |
| Logs | Live terminal-style log with filter and follow |
| Data | Browse products, branches and rates |
| Tools | Call any tool with a schema-validated JSON editor, test any HTTP route, run a smoke test |
| Chat | Streaming chat against the same agent |

It is available only on the machine running Corro; through a tunnel it shows "Not available here". The Tools page uses a vendored, trimmed copy of the Monaco editor (see `server/public/vendor/README.txt` for how it was produced).

## Troubleshooting

| Symptom | Cause and fix |
|---|---|
| Website says it cannot reach the API | The API is not running on `NEXT_PUBLIC_API_URL`, or `CORS_ORIGIN` does not include the site's origin |
| Answers say prices are old | The scheduler is not running (`corro serve` has none) or a crawl failed; see Jobs |
| "database is locked" | Two processes writing at once; WAL and a 15 s busy timeout normally prevent it. Stop stray `corro` processes |
| Ultrafast is missing from the model menu | `LLM_BASE_URL` and `LLM_API_KEY` are not both set |
| Web search says it is unavailable | No `TAVILY_API_KEY_n` set, or every key is out of credits |
| First plugin connect hangs for a minute | `npx` is downloading the package; later connects are fast |
| `pnpm lint` reports errors | The React-hooks rules flag some effects that set state and some ref reads during render. They are unrelated to the type check, which is clean |
| Cargo cannot replace `corro.exe` on Windows | The server is still running; stop it first |

## Releasing

There is no release pipeline. For a public demo: build the website with `NEXT_PUBLIC_API_URL` pointing at the tunnel domain, run `corro up` with `NGROK_URL` set, and read [security-and-privacy.md](security-and-privacy.md) first.
