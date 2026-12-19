# Corro server

The Rust API: agent loop, tools, scrapers, scheduler, MCP plugin host and the control panel. One binary, `corro`, and one SQLite file.

```bash
cargo build --release
target/release/corro up          # API + scheduler (+ ngrok if NGROK_URL is set) on http://localhost:4000
cargo test                       # 237 tests
```

Other commands: `corro serve` (API only), `corro schedule` (jobs only), `corro scrape <name>` where name is one of `parma`, `sas`, `yerevancity`, `rateam`, `cba`, `branches`, `orgbranches`.

Keys are read from `important.env` in the repository root; see [important.env.example](../important.env.example) and [configuration](../docs/configuration.md).

## Layout

```
src/
  main.rs            CLI
  server.rs          router and public handlers
  gate.rs            public requests: blocked routes, rate limits, CORS
  agent/             llm.rs (providers), agent.rs (prompts), stream.rs (loop and events),
                     tools.rs (schemas and tools), context.rs (device context)
  matching/          unit prices, staples, brand key, free text, basket planner
  scrapers/          one module per source
  jobs.rs            scheduler and job history
  db.rs              schema and queries
  taxi.rs, trip.rs   fare and trip-cost models
  rates.rs, exchangeplan.rs, geo.rs, details.rs, foodfacts.rs
  company/           State Register
  web/               Tavily web tools
  plugins/           MCP host and Yerevan City actions
  ops.rs, opsroutes.rs, dbroutes.rs   control panel back end
public/              control panel (plain HTML, CSS, JS)
tests/fixtures/      saved pages used by scraper tests
data/                corro.db (created at start, git-ignored)
```

A file-by-file map is in [architecture.md](../docs/architecture.md#code-map-server).

## Documentation

[Architecture](../docs/architecture.md) · [Agent](../docs/agent.md) · [Data](../docs/data.md) · [HTTP API](../docs/api.md) · [Configuration](../docs/configuration.md) · [Development](../docs/development.md) · [Security and privacy](../docs/security-and-privacy.md)
