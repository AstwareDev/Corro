# Design decisions and known limits

Why Corro is built the way it is. Each entry says what was decided and why, so a change can weigh the original reason.

## Product

| Decision | Why |
|---|---|
| Cost of living in Armenia is the theme: smart basket, best exchange rate, company check, taxi, health | One everyday chain of tasks that need local, live data a general chatbot does not have |
| Corro is not pitched as an "Armenian-speaking chatbot" | Language skill is the model's job and a commodity; the value is local data and tools |
| The model plans and writes; tools own every number | Answers can be checked, and a smaller or cheaper model is enough |
| Website only; no Telegram bot | One polished interface instead of two thin ones |
| Brand is chosen by the agent, not the user | Asking "which brand?" is friction. The agent browses a category, checks brand reputation on the web, and recommends one from real shelf data |
| Company check reports register facts, never "legit" or "scam" | The register proves existence, not honesty |

## Data

| Decision | Why |
|---|---|
| Scrapers fill SQLite on a schedule; the agent does not scrape live for prices | Live-only crawling is slow (a full catalogue takes tens of minutes), SAS search is disallowed and Yerevan City search is weak. Answers stay fast and say when prices were read |
| Live lookups are the explicit exception (register, label details, web, routing, traffic), always cached and labelled | Those need one page per question, not a catalogue |
| Catalogues re-crawl every 3 days, rates every 3 hours | Prices move slowly; rates move through the day |
| Carrefour is not scraped | Its `robots.txt` disallows catalogue and query URLs |
| Matching is deterministic code (units, brand key, stems), not the model | The model's Armenian is unreliable, and results must be reproducible and testable |
| A shop's own shelf unit price beats the size parsed from the name when they differ by more than 15 percent | A 450 ml pack named "1 l" made the cheapest milk a data error |
| Headline saving is the split versus the **best single store**, on items plus trips | Comparing with the priciest store inflates the saving when a store has poor coverage; judges and users will check |
| Every option is charged its trip, single stores included | Otherwise a cheap shop across the city wins for free |

## Money and estimates

| Decision | Why |
|---|---|
| Trip costs are stated assumptions shown next to every number | They are estimates; hiding the assumptions would be dishonest |
| Taxi fare = published tariff + city/suburb split + minutes with live traffic + a demand factor calibrated on real prices | Yandex's published rates are base fares only. A first version that showed them as maximums was wrong by several times against a real ride |
| Corro does not scrape Yandex ride prices | The only scrapers found use Yandex's private endpoints with tokens and rotating proxies to avoid blocking. That is against its terms and block evasion is not something this project builds. Official tariff, user-reported real prices and an official API (when credentials exist) are the legitimate routes |
| Traffic comes from Mapbox, not Google or TomTom | Mapbox lists Armenia in its live-traffic coverage; TomTom and Google do not provide real-time traffic there |
| Exchange savings are never oversold | Spreads between providers are a few tenths of a percent for USD and EUR; once the trip is counted, the nearest open place usually wins. Corro says that |

## Architecture

| Decision | Why |
|---|---|
| Rust backend (axum, tokio, rusqlite), replacing an earlier Express and TypeScript server | Less memory (about 60 MB) and faster; same HTTP API and same SQLite file, so the website did not change |
| One SQLite file, WAL mode | One user's machine, simple to back up and rebuild; no database server to run |
| Server runs on a normal host, not serverless | Long-running scheduler, a local database file, child-process plugins |
| Stateless server, chats in the browser | Privacy and simplicity: nothing about a user to protect or delete |
| The browser talks to the API directly | No proxy layer to maintain; CORS and the public gate protect it |
| Server-sent events over POST for chat | Streams thinking, tool arguments and results as they happen so the UI can show progress |
| Widgets are chosen by the model through `show_widget` | Showing a card for every tool call felt spammed. A server fallback still shows one when the model forgot |
| Tool results reach the model in a compact form; the browser gets the full data | Lower cost and latency, and the UI needs more than the model does |
| Step limits are ceilings, with a web budget and a duplicate-call guard | A live log showed one answer making 31 web calls; credits are the real limit |
| Plugins through MCP, allow-listed and pinned | Extensible without letting the browser run commands |
| No code comments | Intent lives in names, types, tests and these documents, so there is one place to keep accurate |

## Model

| Decision | Why |
|---|---|
| OpenAI-compatible client with several providers; default is a free gateway | Anyone can run Corro without a paid key; a paid endpoint is faster |
| Kimi K3.1 Pro is the model the project is tuned on | It followed tool schemas, answered in the user's language including Armenian, and said when it had not checked something. Small local models (4B) did not |
| Thinking effort is a per-request setting | Reasoning costs time and tokens; the user chooses |
| Research mode raises ceilings and adds one slow web report | Deep answers should be opt-in |

## Known limits

- **Data age.** Prices are as old as the last crawl (up to about 3 days for shops); the sources panel marks old data.
- **Branch prices.** Shops publish one catalogue; branch-level prices and stock are unknown, so one chain-wide price is assumed.
- **Coverage.** Three supermarket chains. Label data for Armenian products is incomplete; the answer says when it is missing.
- **Taxi.** An estimate. Live demand can raise the real price; the deep link shows Yandex's own number. Calibration improves with reported prices.
- **Exchange hours** come from rate.am and can be wrong; places with no published hours are marked unknown.
- **Reputation** is a short web summary of a few brands, not a test; absence of reports is not a good or bad sign.
- **Claims about actions.** The model can still claim it changed a cart without doing it. The prompt forbids it, but the server does not check claims against tool calls.
- **Public deployment.** Plugin state is per server and the rate limiter is in memory, so this is built for a personal machine and a tunnel, not for multi-user hosting.
- **Languages.** The interface is English, Russian and Armenian; the model's Armenian is good but not perfect, so brand and product words are searched in several scripts.
- **No mobile claims.** The page is responsive, but mobile is not a supported or tested target.
