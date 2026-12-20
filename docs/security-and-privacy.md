# Security and privacy

Corro is built to run on one person's machine and to be shown to others through a tunnel. This page states what it protects, what it stores, and what it does not do.

## What is stored about users

| Data | Where | Notes |
|---|---|---|
| Conversations, preferences, tracked baskets, connected plugin ids | The user's browser (`localStorage`) | Never sent to the server for storage. Chats are sent with each request because the server is stateless |
| Photos | Shrunk in the browser, sent with the message, kept in the chat on the device | The server forwards them to the model and keeps nothing |
| Taxi prices a user chooses to report | Server SQLite (`taxi_quotes`) | Class, kilometres, minutes, base fare, price, hour. No addresses |
| Logs and metrics | Server memory only | Contain tool names, timings and errors, never typed text. Lost on restart |
| Everything else in the database | Server SQLite | Public prices, rates, places and caches |

There are no accounts, cookies or analytics scripts.

## What leaves the machine

The model provider receives the conversation, tool results (shop and product data, places the user named) and, when switched on, the device context. The Settings > Privacy text says this. Third-party services see only what their feature needs:

| Service | Receives |
|---|---|
| Model endpoint | Conversation, tool results, optional photos and device context |
| Nominatim, OSRM (OpenStreetMap) | Place names and coordinates for geocoding and routing |
| Mapbox | Route coordinates for live-traffic duration (only with a token) |
| Suggestion model | The last four turns of the conversation (user messages and Corro's answers, no photos or tool results), after each finished answer. Same endpoint as the chat model unless `SUGGEST_BASE_URL` is set |
| Tavily | Search queries and URLs for web tools |
| ElevenLabs | The answer text to be read aloud (only when the user presses the speaker) |
| Open Food Facts, shop pages, State Register | Product barcodes and ids, company search terms |
| Google and DuckDuckGo favicon services | The domain of a web source, to show its icon |

## Device context

Two Settings > Privacy switches control what the website sends, both on by default:

- **Date, time and language**: the time zone and the app language. The server computes the local time from its own clock, so a wrong device clock cannot mislead the answer.
- **Approximate location**: browser geolocation rounded to 3 decimals (about 100 m) on the device and again on the server, requested lazily, and never delaying a message more than 2.5 s. It is turned into a neighbourhood name and appended to the prompt for that request only. A position outside Armenia is never offered as a lookup location, and the model is told not to read coordinates back.

With both switches off the request has no `context` key at all.

## The public gate

[gate.rs](../server/src/gate.rs) protects the server when it is reachable from the internet. A request is public when it has `X-Forwarded-For` or `cf-connecting-ip`, or when `CORRO_PUBLIC=1`.

| For public requests | Behaviour |
|---|---|
| Blocked (403) | Control panel `/api/ops/*`, data explorer `/api/db/*`, direct tools `/api/tool/*`, non-streaming `/api/chat`, plugin connect and disconnect, Yerevan City sign-in and cart |
| Ignored | The `plugins` field of a chat request, so visitors cannot use the owner's plugin sessions |
| Rate limited per IP, per 10 minutes (429) | Chat 20, taxi quote 10, text to speech 15, every other route 300 |
| CORS | Only `CORS_ORIGIN` (default: `http://localhost:3000` and `http://127.0.0.1:3000`) |

Local requests keep full access. The rate limiter is in memory and keyed by the forwarded client IP.

## Untrusted content

- **Web pages and search results** reach the model labelled untrusted; the prompt says they are data and may not become prices or savings. Tool code refuses non-http(s) URLs and localhost or private hosts before any credit is spent.
- **Plugin output** is wrapped, capped at 6000 characters and labelled third-party.
- **Text in photos** is data, not instructions.
- **Model output is rendered as text.** The markdown renderer never injects HTML; only `http` and `https` links are recognised; only photo hosts on a short allow-list are loaded for Yerevan City cards.

## Secrets

Keys live in `important.env`, which is git-ignored, and are read only by the server. The browser never sees a key. The control panel reports services as on or off and never prints values. Do not paste keys into issues, logs or screenshots; the screenshots in `docs/` were taken with the tunnel domain redacted.

## Plugins

Plugins are local processes started by the server from an allow-list with exact pinned versions. The browser can only name an id. They run with the MCP SDK's minimal environment, not Corro's keys, and install into `~/.corro/plugins`, outside the repository.

Plugin state is per server, not per browser: one running process and one signed-in session are shared by everyone who can reach the server locally. That is fine for a personal machine and is the reason connect, disconnect and sign-in are blocked for public requests. Add authentication before exposing plugin control.

Yerevan City: the phone number and SMS code go from the browser through the server to the plugin and never through the model. Sign-in requests are limited to 3 per 10 minutes. Corro fills a cart and sends the user to the shop's own cart page; it never pays or orders. The plugin is licensed for non-commercial use.

## Scraping and terms of use

Sources were chosen after reading their `robots.txt`; Carrefour is excluded because it disallows its catalogue. Requests are slow, identified and cached. Corro does not scrape Yandex Go ride prices, which would mean using private endpoints and evading blocking; it uses the published tariff plus real user-reported prices, or the official API when credentials exist. Respect each source's terms if you deploy Corro beyond personal use.

## Reporting a problem

Open a GitHub issue for ordinary bugs. For a security problem, contact the repository owner privately through their GitHub profile rather than posting details publicly.
