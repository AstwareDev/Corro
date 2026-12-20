# Architecture

<p align="center"><img src="diagrams/architecture.svg" alt="Web app, Rust API with agent, tools, database and scheduler, plus the model, live web, plugins and local sources" width="100%"></p>

## The idea in one paragraph

A language model is good at understanding a request and writing an answer, and bad at knowing today's price of milk in Yerevan. Corro splits the work: the model decides *which tools to call* and *how to phrase the answer*; the tools read real data (a local database filled by scrapers, plus a few live lookups) and return structured results. The website draws those results as widgets and shows the tool calls as sources, so a user can see where each number came from.

## Processes and ports

| Process | Port | Started by | Purpose |
|---|---|---|---|
| `corro` (Rust) | 4000 | `corro up` / `corro serve` | HTTP API, agent, tools, control panel, and (with `up` or `schedule`) the job scheduler |
| Next.js | 3000 | `pnpm dev` in `Web/` | The website; talks to the API directly from the browser |
| `ngrok` (optional) | n/a | `corro up` when `NGROK_URL` is set | Publishes port 4000 on a static domain |
| MCP plugins (optional) | stdio | the API, on demand | `yerevan-aqi-mcp`, `yerevan-city-mcp`, run through `npx` |

There is no separate database server: the API opens one SQLite file, `server/data/corro.db`, in WAL mode.

## Life of one question

<p align="center"><img src="diagrams/question-flow.svg" alt="A question goes to the agent, which checks several sources and returns one verified answer" width="100%"></p>

1. The browser sends `POST /api/chat/stream` with the conversation, the chosen speed and thinking effort, optional photos, the connected plugins and an optional device context (time zone, language, rounded location). See [api.md](api.md).
2. The public gate ([gate.rs](../server/src/gate.rs)) applies rate limits and blocks admin routes for tunnelled visitors.
3. [stream.rs](../server/src/agent/stream.rs) builds the system prompt (base prompt, optional Research prompt, optional device-context block), keeps the last 12 turns, and starts the loop.
4. Each loop round calls the model with the tool schemas. The model streams `thinking`, `text` and tool calls. Independent tool calls run in parallel.
5. Every tool call is normalised, executed ([tools.rs](../server/src/agent/tools.rs)) and emitted to the browser as a `tool_result` carrying the full verified data. The model only sees a compact copy.
6. The loop ends as soon as the model answers without a tool call (the step limits are ceilings, never targets), or when it calls `ask_user`.
7. The model may call `show_widget` to choose which result to draw as a card. If it used card-worthy data but chose none, the server picks one.
8. The stream ends with `done`. The browser stores the chat in `localStorage`; the server keeps nothing about the conversation.

## Design principles

- **Tools own the numbers.** The model never invents a price, rate or fact. The system prompt and server-side guardrails enforce this ([agent.md](agent.md#honesty-rules)).
- **The agent does not scrape for prices.** Scrapers fill the database on a schedule; the agent queries it in milliseconds and reports when the prices were read. The few live lookups (State Register, label details, web search, routing, traffic) are explicit exceptions, cached and labelled.
- **Deterministic matching.** Which product is "the same" across shops is decided by code (units, brand key, stems), not by the model. See [data.md](data.md#product-matching).
- **Privacy by absence.** No accounts, no server-side chat history, no logging of what users type. See [security-and-privacy.md](security-and-privacy.md).
- **Optional everything.** A missing key disables only its own feature; the app still starts and says what is unavailable.

## Code map: server

All server code is in [server/src](../server/src). The crate is a library (`corro_server`, [lib.rs](../server/src/lib.rs)) plus one binary, `corro` ([main.rs](../server/src/main.rs)). Tests live next to the code in `#[cfg(test)]` modules; HTML fixtures for scraper tests are in [server/tests/fixtures](../server/tests/fixtures).

### Entry and HTTP

| File | Responsibility |
|---|---|
| [main.rs](../server/src/main.rs) | CLI: `up`, `serve`, `schedule`, `scrape <name>`. `up` runs API, scheduler and the optional ngrok child process together |
| [server.rs](../server/src/server.rs) | The axum router and every public handler: health, tools, chat (stream and non-stream), plugins, Yerevan City actions, taxi quote, text to speech. Request cleaning (messages, images, plugin ids) |
| [gate.rs](../server/src/gate.rs) | Public-request detection, blocked admin routes, per-IP rate limits, CORS allow-list |
| [opsroutes.rs](../server/src/opsroutes.rs) | `/api/ops/*`: state snapshot, live SSE stream, job history, run-a-job |
| [dbroutes.rs](../server/src/dbroutes.rs) | `/api/db/*`: read-only data explorer used by the control panel |
| [ops.rs](../server/src/ops.rs) | In-memory observability: log ring buffer (1000 lines), request and chat counters, latency percentiles, per-minute series, service status |
| [config.rs](../server/src/config.rs) | Root directory, database path, `important.env` loading, `env()` helper, scraper user agent and request delay |
| [http.rs](../server/src/http.rs) | Polite HTTP client for scrapers (host delay, retries) |

### Agent

| File | Responsibility |
|---|---|
| [agent/llm.rs](../server/src/agent/llm.rs) | Provider selection (`nim`, `local`, `groq`, `custom`), OpenAI-compatible streaming client, reasoning effort mapping, friendly error messages |
| [agent/agent.rs](../server/src/agent/agent.rs) | System prompt, Research prompt, local-brand knowledge base, non-streaming agent loop |
| [agent/stream.rs](../server/src/agent/stream.rs) | The streaming agent loop and SSE event model: steps, retries on rate limits and invalid tool calls, web budget, duplicate-call guard, widget fallback, clarifying-question fallback |
| [agent/tools.rs](../server/src/agent/tools.rs) | Tool schemas, argument normalisation, execution of every tool, the compact view the model sees (`for_model`), widget rules |
| [agent/context.rs](../server/src/agent/context.rs) | Device context: validation, server-side local time, rounding, the "user context" prompt block |

### Data and matching

| File | Responsibility |
|---|---|
| [db.rs](../server/src/db.rs) | SQLite schema and migrations, the shared `Db` handle, product and rate queries |
| [scrapers/](../server/src/scrapers) | One module per source: `parma`, `sas`, `yerevancity`, `rateam`, `cba`, `branches`, `orgbranches` |
| [jobs.rs](../server/src/jobs.rs) | Job definitions, the scheduler, run history, lanes, retry rules |
| [units.rs](../server/src/units.rs) | Parsing pack sizes and fat percentages from product names, unit price in AMD per litre / kg / piece |
| [matching/types.rs](../server/src/matching/types.rs) | The staple type table (milk, bread, eggs, ...) with aliases in hy / ru / en |
| [matching/text.rs](../server/src/matching/text.rs) | Brand extraction and the phonetic brand key; inflection-tolerant token matching |
| [matching/search.rs](../server/src/matching/search.rs) | Staple search ranked by unit price, implausible-price filter, cross-store same-product groups |
| [matching/freetext.rs](../server/src/matching/freetext.rs) | Free-text search over the whole catalogue with cross-script transliteration |
| [matching/browse.rs](../server/src/matching/browse.rs) | Category browsing, brand grouping, candidate brands for reputation checks |
| [matching/basket.rs](../server/src/matching/basket.rs) | Basket planner: best single store versus best split, trip costs included |
| [rates.rs](../server/src/rates.rs) | Best exchange quotes, market median, comparison with the Central Bank rate |
| [exchangeplan.rs](../server/src/exchangeplan.rs) | Ranking exchange places by net amount after the trip, open-now filter |
| [details.rs](../server/src/details.rs) | Product label details fetched on demand from shop pages, health flags |
| [foodfacts.rs](../server/src/foodfacts.rs) | Open Food Facts lookup (Nutri-Score, NOVA, additives, allergens) |
| [company/eregister.rs](../server/src/company/eregister.rs) | State Register search and company page parsing, rule-based signals |

### Location, trips and taxi

| File | Responsibility |
|---|---|
| [geo.rs](../server/src/geo.rs) | Geocoding (Nominatim, cached), reverse geocoding, street snapping, distances (OSRM with a straight-line fallback) |
| [trip.rs](../server/src/trip.rs) | Trip cost per transport mode (walk, bus, taxi, car), the planner's `TripCost` function |
| [taxi.rs](../server/src/taxi.rs) | Yandex Go published tariffs, city and suburb kilometres, fare model, demand multiplier calibrated by real quotes, optional official price API, traffic-aware duration |

### Integrations

| File | Responsibility |
|---|---|
| [web/tavily.rs](../server/src/web/tavily.rs) | Web search, extract, crawl, map and research through Tavily; key rotation, cache, URL hygiene |
| [plugins/host.rs](../server/src/plugins/host.rs) | MCP plugin host: registry of allow-listed servers, start/stop, tool listing, call, result wrapping |
| [plugins/city.rs](../server/src/plugins/city.rs) | Yerevan City account actions: sign-in, cart fill, product cards |
| [tts.rs](../server/src/tts.rs) | Read-aloud through ElevenLabs with a SQLite clip cache |
| [suggest.rs](../server/src/suggest.rs) | Follow-up prompt suggestions for the prompt bar |

### Static assets

[server/public](../server/public) holds the control panel (plain HTML, CSS and JavaScript, no framework): `index.html`, `app.css`, `app.js`, `lab.js`, `icons.js` and vendored Monaco editor files in `vendor/`.

## Code map: web

All web code is in [Web/src](../Web/src). It is a client-side app on top of Next.js: one page, no server components that fetch data, no accounts.

### Routes (`app/`)

| File | Purpose |
|---|---|
| [app/layout.tsx](../Web/src/app/layout.tsx), [page.tsx](../Web/src/app/page.tsx) | Metadata and structured data; the single page that mounts `<App />` with crawler-readable text |
| [app/globals.css](../Web/src/app/globals.css) | Design tokens, answer prose, editor, widget-list styles (Tailwind 4) |
| `manifest.ts`, `robots.ts`, `sitemap.ts`, icons | SEO and PWA files picked up by Next.js |
| [app/calibrate/](../Web/src/app/calibrate) | Private, unindexed phone page for collecting real taxi prices |

### Components (`components/`)

| File | Purpose |
|---|---|
| [App.tsx](../Web/src/components/App.tsx) | Root state: chats, preferences, streaming, privacy switches, keyboard shortcuts, layout |
| [Composer.tsx](../Web/src/components/Composer.tsx), [MdEditor.tsx](../Web/src/components/MdEditor.tsx) | Prompt bar: speed and thinking menu, Research switch, photos, live-markdown editor |
| [MessageView.tsx](../Web/src/components/MessageView.tsx), [Markdown.tsx](../Web/src/components/Markdown.tsx) | One message; safe markdown renderer with word-by-word reveal while streaming |
| [ToolTrace.tsx](../Web/src/components/ToolTrace.tsx), [SourcesPanel.tsx](../Web/src/components/SourcesPanel.tsx) | The step list with inputs and outputs, and the per-answer sources panel |
| [widgets/](../Web/src/components/widgets) | Widgets the model chooses: taxi ride, shopping list, food facts, air quality, Yerevan City cart and products; `index.tsx` maps widget ids to components |
| [cards/](../Web/src/components/cards) | Result cards for basket, exchange, company, stores, products, brands and web results; `kit.tsx` is the shared design kit, `Logo.tsx` resolves real logos |
| [SettingsModal.tsx](../Web/src/components/SettingsModal.tsx), [PluginsModal.tsx](../Web/src/components/PluginsModal.tsx), [SavingsModal.tsx](../Web/src/components/SavingsModal.tsx), [SearchModal.tsx](../Web/src/components/SearchModal.tsx) | Dialogs |
| [Sidebar.tsx](../Web/src/components/Sidebar.tsx), [ChatMenu.tsx](../Web/src/components/ChatMenu.tsx) | Chat history rail |
| [Mascot.tsx](../Web/src/components/Mascot.tsx) | React wrapper around the mascot engine; state-driven modes and drag physics |
| [CityActions.tsx](../Web/src/components/CityActions.tsx), [SavingsContext.tsx](../Web/src/components/SavingsContext.tsx), [PluginsContext.tsx](../Web/src/components/PluginsContext.tsx), [TrackButton.tsx](../Web/src/components/TrackButton.tsx) | Plugin sign-in and cart actions; shared state for tracked plans and connected plugins |
| [Brand.tsx](../Web/src/components/Brand.tsx), [BoltIcon.tsx](../Web/src/components/BoltIcon.tsx) | The Corro mark, wordmark and lockup; the Ultrafast icon |

### Libraries (`lib/`)

| File | Purpose |
|---|---|
| [api.ts](../Web/src/lib/api.ts) | API base URL, the SSE chat client (`streamChat`), plugin and Yerevan City calls, shared types |
| [chats.ts](../Web/src/lib/chats.ts) | Chat persistence in `localStorage`, applying stream events to a message |
| [sources.ts](../Web/src/lib/sources.ts), [sourcesCopy.ts](../Web/src/lib/sourcesCopy.ts) | Pure logic and translated copy for the sources panel (origins, freshness, failures) |
| [savings.ts](../Web/src/lib/savings.ts) | Tracked baskets and exchanges: storage, verdicts, totals, re-check scheduling |
| [context.ts](../Web/src/lib/context.ts) | Device context builder (time zone, language, rounded location) behind the privacy switches |
| [i18n.ts](../Web/src/lib/i18n.ts) | English, Russian and Armenian strings |
| [attach.ts](../Web/src/lib/attach.ts) | Photo handling: shrink in the browser, paste and drop |
| [mdEdit.ts](../Web/src/lib/mdEdit.ts), [mdLive.ts](../Web/src/lib/mdLive.ts) | Prompt-bar editor logic and live markdown styling |
| [plugins.ts](../Web/src/lib/plugins.ts), [pluginWidgets.ts](../Web/src/lib/pluginWidgets.ts) | Plugin catalogue text and plugin widget selection |
| [speech.ts](../Web/src/lib/speech.ts), [format.ts](../Web/src/lib/format.ts), [site.ts](../Web/src/lib/site.ts), [calibration-trips.ts](../Web/src/lib/calibration-trips.ts) | Read-aloud playback, number and date formatting, site constants, calibration trip list |

### Mascot engine

[mascot/corro-mascot.js](../Web/src/mascot/corro-mascot.js) is a dependency-free SVG and spring-physics engine (typed by `corro-mascot.d.ts`). It knows nothing about the app: `Mascot.tsx` feeds it modes (wave, follow, working, success, confused, sleep, drag, teleport).

## Where state lives

| State | Location | Notes |
|---|---|---|
| Conversations | Browser `localStorage` (`corro.chats.v1`) | Sent to the server with each request, never stored there |
| Tracked baskets and exchanges | Browser (`corro.savings.v1`) | Tracked plans are kept on the device |
| Preferences, connected plugin ids, mascot position, sidebar | Browser, other `corro.*` keys | |
| Prices, rates, locations, caches | Server SQLite | Public data only |
| Taxi quotes reported by users | Server SQLite (`taxi_quotes`) | Route statistics only, no addresses |
| Plugin processes and sign-in sessions | Server, per plugin | Shared by every browser; see [security-and-privacy.md](security-and-privacy.md) |
| Logs and metrics | Server memory | Lost on restart; never contain what a visitor typed |
