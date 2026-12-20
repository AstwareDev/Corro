# HTTP API

The server listens on `http://localhost:4000` (`PORT` changes it). All bodies are JSON unless noted. Routes are defined in [server.rs](../server/src/server.rs), [opsroutes.rs](../server/src/opsroutes.rs) and [dbroutes.rs](../server/src/dbroutes.rs).

**Local versus public.** A request is *public* when it carries `X-Forwarded-For` or `cf-connecting-ip` (it came through a tunnel or proxy) or when `CORRO_PUBLIC=1` is set. Public requests lose the admin routes and are rate-limited; see [security-and-privacy.md](security-and-privacy.md#the-public-gate). The tables below mark routes that are local-only.

Body limits: 20 KB for every route, except `POST /api/chat/stream` (9 MB, to carry photos) and `POST /api/tts` (64 KB).

## Overview

| Method | Path | Public | Purpose |
|---|---|---|---|
| GET | `/api/health` | yes | `{ok, products, speeds, voice}` |
| GET | `/api/tools` | yes | The tool schemas the model sees |
| POST | `/api/chat/stream` | yes (20 per 10 min per IP) | Streaming chat over SSE. **The main route** |
| POST | `/api/chat` | local only | Non-streaming chat: `{reply, tools}` |
| POST | `/api/tool/{name}` | local only | Run one tool directly, no model |
| POST | `/api/taxi/quote` | yes (10 per 10 min) | Report a real taxi price to calibrate estimates |
| POST | `/api/tts` | yes (15 per 10 min) | Read an answer aloud: `audio/mpeg` |
| POST | `/api/suggest` | yes (30 per 10 min) | Follow-up prompt suggestions for the prompt bar |
| GET | `/api/city/products?ids=1,2` | yes | Product cards from yerevan-city.am |
| GET | `/api/plugins` | yes | Plugin status |
| POST | `/api/plugins/{id}/connect`, `/disconnect` | local only | Start or stop a plugin |
| GET | `/api/plugins/yerevan-city/session` | yes | `{connected, signedIn}` |
| POST | `/api/plugins/yerevan-city/login`, `/login/confirm`, `/cart` | local only | Sign in and fill the cart |
| GET | `/api/db/summary`, `/products`, `/branches`, `/orgbranches`, `/rates` | local only | Read-only data explorer |
| GET | `/api/ops/state`, `/stream`, `/history` | local only | Control panel data |
| POST | `/api/ops/jobs/{name}/run` | local only | Start a refresh job |

Everything else under `/` is served from `server/public` (the control panel). Unknown paths and wrong methods answer 404.

## `GET /api/health`

```json
{"ok": true, "products": 54513, "speeds": ["standard", "ultrafast"], "voice": true}
```

`speeds` lists the modes this server can run (`ultrafast` appears only when `LLM_BASE_URL` and `LLM_API_KEY` are set). `voice` is true when `ELEVENLABS_API_KEY` is set; the website hides the read-aloud button otherwise.

## `POST /api/chat/stream`

Request:

```json
{
  "messages": [
    {"role": "user", "content": "Where is milk cheapest?", "images": ["data:image/jpeg;base64,..."]}
  ],
  "speed": "ultrafast",
  "effort": "off",
  "research": false,
  "plugins": ["yerevan-aqi"],
  "context": {"tz": "Asia/Yerevan", "lang": "en", "location": {"lat": 40.185, "lon": 44.514, "acc": 30}}
}
```

| Field | Notes |
|---|---|
| `messages` | Whole conversation each time; the server keeps no history. Only `user` and `assistant` turns with non-empty text are used, the last 12 are sent to the model, each cut at 1000 characters. The last message must be from the user, otherwise 400 |
| `messages[].images` | Only the newest user message keeps images: at most 3, each a `data:image/(jpeg|png|webp);base64,...` URL of about 2.5 MB or less. Invalid ones are dropped |
| `speed` | `standard` or `ultrafast`. Omitted: the server's `LLM_PROVIDER` |
| `effort` | `off`, `low`, `high`, `max`. Omitted: the legacy boolean `thinking` (true means `low`) |
| `research` | `true` for the higher step ceiling, longer answers and `web_research` |
| `plugins` | Ids of plugins the user connected. Unknown ids are dropped, stopped ones are started. **Ignored on public requests** |
| `context` | Optional; validated server-side. Omit the key entirely when the user has switched sharing off |

Response: `text/event-stream`. Frames are `event: <type>` and `data: <json>`; every `data` also contains `type`. Read it with `fetch` and `response.body.getReader()` (EventSource cannot POST). Abort the fetch to cancel the turn.

| Event | Data | Meaning |
|---|---|---|
| `step` | `{n}` | A model round starts |
| `thinking` | `{text}` | Reasoning delta (only when effort is not `off`) |
| `text` | `{text}` | Answer delta; may appear before a tool call |
| `replace` | `{text}` | The answer text so far is replaced by this string (used when a question replaces planning notes) |
| `tool_start` | `{id, name}` | The model began a tool call; several may start before their results |
| `tool_args` | `{id, delta}` | Raw JSON argument text in pieces; do not parse before the result |
| `tool_result` | `{id, name, args, result, ms}` | The tool ran; `result` is the verified data |
| `notice` | `{message}` | Non-fatal status: rate limit wait, retry, plugin could not start |
| `done` | `{reply, steps, ms}` | The final answer. The stream ends |
| `error` | `{message}` | Fatal for this turn. The stream ends |

Typical order: `step`, `thinking*`, `tool_start`, `tool_args*`, `tool_result`, `step`, `thinking*`, `text*`, `done`.

A clarifying question ends the stream with a `tool_result` named `ask_user` (`{ok, question, options}`), optionally a `replace`, then `done` with the question as `reply`. The user's answer arrives as the next ordinary user message.

The web client for this route is `streamChat` in [Web/src/lib/api.ts](../Web/src/lib/api.ts); `applyEvent` in [Web/src/lib/chats.ts](../Web/src/lib/chats.ts) folds events into a message.

## `POST /api/chat` (local only)

Same request, but waits and returns `{"reply": "...", "tools": [{"name", "args", "result"}]}`. 400 when `messages` is empty or does not end with a user turn.

## Tool results

`tool_result.result` is the structure the website draws. Prices are AMD; `prices_as_of` is the ISO time of the oldest price used. Tool arguments and descriptions are in `GET /api/tools`; the exact result shapes are easiest to see live: run a tool from the control panel's Tools page or with `POST /api/tool/{name}` locally. The important contracts:

- `compare_basket`: `single_store_totals_amd` (only stores stocking everything, cheapest first), `stores_missing_items`, `cheapest_split {total_amd, extra_trip_cost_amd, stores, buy[]}`, `saving_vs_best_single_store_amd` (the headline number), `best_single_store`, `not_found`, and `trip` when a location was given and found (`mode`, `distance_source` `osrm` or `estimate`, `assumptions`, `nearest[]`, `best_single`, `split`). Buy rows for Yerevan City carry `cart_add`.
- `find_product`: `cheapest_per_store[]`, `cheapest_overall[]`, `total_matches`, `prices_as_of`; each hit has a `ref` (`store:store_id`) for `product_details`.
- `best_exchange_rate`: `best[]`, `market_median_amd`, `vs_central_bank`, totals at best and at median, and `with_trip` (with `ranking[]` by net amount, `open_now`, `net_saving_vs_nearest_amd`) when a location was given.
- `company_lookup`: `found`, `companies[]` (status, registration, tax id, address, `signals[]` with level `ok`, `warn` or `bad`), `other_matches`, `disclaimer`.
- `taxi_price`: `from`, `to`, `km`, `km_outside_city`, `minutes`, `route[]`, `classes[]` (`from_amd`, `typical_low_amd`, `typical_amd`, `typical_high_amd`, optional `live_amd` and `eta_min`), `estimate` (`prior`, `blended`, `calibrated` or `yandex_api`), `traffic`, `deeplink`, `assumptions`.
- Web tools return `{ok: true, ...}` or `{ok: false, reason}`; bad input returns `{error}`.
- Plugin tools return `{plugin, tool, data, note, error?}`.
- Any tool may return `{error}`; show it plainly.

## `POST /api/taxi/quote`

```json
{"class": "start", "km": 5.8, "km_out": 0, "minutes": 14, "base_amd": 700, "price_amd": 900, "traffic": "mapbox"}
```

Returns `{ok: true, low, likely, high, n, basis}` or 400 `{ok: false, error}`. Stores route statistics only, never addresses. `traffic` is optional (`mapbox` or `none`).

## `POST /api/tts`

`{"text": "...", "lang": "en"}` returns `audio/mpeg`. Markdown, links and code are stripped and the text is cut at about 2500 characters; `lang` (`hy`, `ru`, `en`) only chooses how the dram sign is spoken. 400 nothing to read, 503 no key, 502 provider error.

## `POST /api/suggest`

`{"messages": [{"role", "content"}, ...], "lang": "en"}` (the last message must be Corro's answer; only the last four turns are used) returns `{"suggestions": ["...", "..."]}`: up to three short messages the user might send next, written as the user in the user's language. Any model failure or timeout (25 s) returns an empty list with status 200, so the website simply shows nothing. 400 when the last message is not an assistant answer. Public requests are limited to 30 per 10 minutes. Logs record only the count and timing, never the conversation.

## Plugins

`GET /api/plugins` returns `{"plugins": [{"id", "status", "tools": [{"name", "description"}], "error?"}]}`, with `status` one of `off`, `connecting`, `connected`, `error`. `connect` and `disconnect` return the same object for one plugin (unknown id: 404). The first connect can take 20 to 60 seconds because `npx` downloads the package.

Yerevan City routes need the plugin connected (otherwise 409):

| Route | Body | Result |
|---|---|---|
| `GET .../session` | none | `{connected, signedIn, error?}` |
| `POST .../login` | `{phone}` | Sends an SMS. Phone must match `^\+?\d{8,15}$`; at most 3 requests per 10 minutes server-wide |
| `POST .../login/confirm` | `{phone, code}` | `{ok, error?}` |
| `POST .../cart` | `{items: [{productId, count? \| grams?}]}` | Adds up to 40 lines to the signed-in account's cart; out-of-stock lines are removed again and listed in `missing`. Returns `{ok, needs_login?, added[], missing[], failed[], cart?}` |

## `GET /api/city/products`

`?ids=170174,102720` (up to 12) returns `{"products": [{"id", "name", "photo", "description", "brand", "category", "url"}]}`. Unknown or failed ids are omitted without error. `photo` is only ever a Yerevan City media URL or null. Cached 24 hours.

## Control panel routes (local only)

- `GET /api/ops/state`: one snapshot of uptime, scheduler, jobs, HTTP and chat statistics, tool usage, data freshness and service status (booleans and text, never key values).
- `GET /api/ops/stream`: SSE with `hello {logs, state}`, then `state` every 2 s and `log` and `job` events as they happen.
- `GET /api/ops/history?limit=`: recent job runs.
- `POST /api/ops/jobs/{name}/run`: 202 started, 404 unknown job, 409 already running (or another crawl in the same lane). Job names: `rateam`, `cba`, `branches`, `orgbranches`, `yerevancity`, `parma`, `sas`.
- `GET /api/db/summary` and `/api/db/products?store&unit&q&sort&limit&offset`, `/api/db/branches?store`, `/api/db/orgbranches?provider&kind`, `/api/db/rates?currency&kind&channel&limit`: read-only browsing; `limit` is at most 200.

## Errors

Validation errors are 400 with `{"error": "..."}`. Streams report problems as an `error` event rather than a status code once they have started. A public request to a blocked route gets 403; a rate-limited one gets 429.
