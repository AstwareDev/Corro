# Configuration

Corro reads `important.env` from the repository root (next to `README.md`) at start-up, through [config.rs](../server/src/config.rs). Copy [important.env.example](../important.env.example) to `important.env` and uncomment what you have. The file is git-ignored; never commit it.

Every variable is optional. A feature without its key switches itself off, and the control panel's Overview shows which services are on.

## Model

| Variable | Default | Meaning |
|---|---|---|
| `LLM_PROVIDER` | `nim` | `nim`, `custom`, `groq` or `local`. See [agent.md](agent.md#model-providers) |
| `LLM_BASE_URL` | per provider | OpenAI-compatible base URL. Required for `custom` |
| `LLM_API_KEY` | none | Bearer token for `custom` |
| `LLM_MODEL` | per provider | Model id |
| `LLM_EFFORT` | `none` | Default reasoning effort when the request does not set one |
| `GROQ_API_KEY`, `GROQ_MODEL` | none | Used when `LLM_PROVIDER=groq` |

Prompt suggestions (the ghost text in the prompt bar) use their own model:

| Variable | Default | Meaning |
|---|---|---|
| `SUGGEST_BASE_URL` | unset | OpenAI-compatible base URL that serves the suggestion model. Unset: the chat model (Ultrafast route, thinking off) writes the suggestions |
| `SUGGEST_API_KEY` | none | Bearer token for that endpoint |
| `SUGGEST_MODEL` | `qwen4-35b-a3b` | Model id sent to it. The request also sends `chat_template_kwargs.enable_thinking=false` |

The website's Standard speed uses the NIM gateway and Ultrafast uses the `custom` endpoint, so setting `LLM_BASE_URL` and `LLM_API_KEY` is what makes Ultrafast available.

## Web search

| Variable | Meaning |
|---|---|
| `TAVILY_API_KEY_1`, `TAVILY_API_KEY_2`, ... | Tavily keys for the `web_*` tools and brand reputation. Keys rotate round robin and a key is skipped on authorisation or quota errors. `TAVILY_API_KEY` (no number) also works |

Credits are the real limit: results are cached and each answer has a web budget (see [agent.md](agent.md#the-loop)).

## Other integrations

| Variable | Meaning |
|---|---|
| `MAPBOX_TOKEN` | Live traffic for taxi durations (server-side only). Without it, free-flow time from OSRM is used and the answer says so |
| `ELEVENLABS_API_KEY` | Read-aloud. `ELEVENLABS_VOICE_ID` and `ELEVENLABS_MODEL` (default `eleven_v4`) override the voice and model |
| `YANDEX_TAXI_CLID`, `YANDEX_TAXI_APIKEY` | Official Yandex Go price API, only if you have credentials; replaces the estimate |

## Server

| Variable | Default | Meaning |
|---|---|---|
| `PORT` | `4000` | API port |
| `CORS_ORIGIN` | unset | Comma-separated origins allowed to call the API from a browser, or `*`. Unset: local requests allow any origin and public (tunnelled) requests allow only `http://localhost:3000` and `http://127.0.0.1:3000`. Set: only the listed origins, for local and public requests alike. Set it to your site's address when you publish the API |
| `NGROK_URL` | none | An ngrok static domain without `https://`; `corro up` starts the tunnel |
| `CORRO_PUBLIC` | unset | Set to `1` to treat every request as public (for example behind a reverse proxy that does not add `X-Forwarded-For`) |
| `CORRO_ROOT` | the `server/` directory | Where `data/` and `public/` are looked up |

## Trip and taxi tuning

Estimates use these assumptions, and widgets show them. Override only when a real tariff changes.

| Variable | Default | Meaning |
|---|---|---|
| `BUS_FARE_AMD` | `150` | Bus fare per leg |
| `CAR_FUEL_PER_KM_AMD` | `40` | Fuel cost per km for car trips |
| `TAXI_MIN_AMD` | `300` | Start-class minimum fare |
| `TAXI_INCLUDED_KM`, `TAXI_INCLUDED_MIN` | `1`, `2.5` | Kilometres and minutes covered by the minimum |
| `TAXI_PER_KM_AMD`, `TAXI_PER_MIN_AMD` | `60`, `15` | Rates after the included part |
| `TAXI_ROUND_AMD` | `100` | Fares are rounded up to this step |
| `TAXI_TYPICAL` | `1.3` | Demand factor used for taxi legs inside basket and exchange plans |

## Website

Set in the environment of `pnpm dev` or `pnpm build` in `Web/` (a `Web/.env.local` file works):

| Variable | Default | Meaning |
|---|---|---|
| `NEXT_PUBLIC_API_URL` | `http://localhost:4000` | Where the browser sends API requests. Baked in at build time |
| `NEXT_PUBLIC_SITE_URL` | `http://localhost:3000` | Canonical URL for SEO, sitemap and social cards. Set it to the real address when deploying |

## Files and folders

| Path | Created by | Notes |
|---|---|---|
| `important.env` | you | Secrets. Git-ignored |
| `server/data/corro.db` | the server | SQLite database (WAL files next to it). Git-ignored |
| `server/target/` | cargo | Build output. Git-ignored |
| `~/.corro/plugins` | the plugin host | Where plugin packages are installed |
| `~/.yerevan-city-mcp/session.json` | the Yerevan City plugin | The signed-in session; delete it to sign out |

## Logging

Logs are an in-memory ring buffer (1000 lines) shown in the control panel and streamed over SSE. They contain tool names, timings and errors, never what a visitor typed. Nothing is written to disk, so a restart clears them.
