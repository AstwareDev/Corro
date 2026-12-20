# The agent

The agent is a tool-calling loop around an OpenAI-compatible chat model. The code is in [server/src/agent](../server/src/agent). This page explains what it can do, how a request is shaped, and which rules keep its answers honest.

## Model providers

[llm.rs](../server/src/agent/llm.rs) talks to any OpenAI-compatible `/chat/completions` endpoint with streaming. `LLM_PROVIDER` picks the defaults:

| `LLM_PROVIDER` | Endpoint | Default model | Use |
|---|---|---|---|
| `nim` (default) | A free NVIDIA NIM gateway | `moonshotai/kimi-k3.1-pro` | Works with no key; slower (tens of seconds) |
| `custom` | `LLM_BASE_URL` + `LLM_API_KEY` | `moonshotai/Kimi-K3.1-Pro` | A paid, faster endpoint; answers in about 5 to 15 s |
| `groq` | Groq | `qwen/qwen3.8-27b` (`GROQ_MODEL`) | Fallback; free-tier token caps apply |
| `local` | `http://127.0.0.1:1234/v1` (LM Studio) | `google/gemma-4-e2b` | Offline experiments; weak at Armenian and tools |

`LLM_BASE_URL`, `LLM_MODEL` and `LLM_EFFORT` override the defaults. Photo input needs a vision model; the Kimi endpoints accept images, the groq and local defaults do not.

### Per-request modes

The website sends these on every chat request ([api.md](api.md#post-apichatstream)):

| Field | Values | Effect |
|---|---|---|
| `speed` | `standard`, `ultrafast` | `standard` uses the NIM gateway; `ultrafast` uses the `custom` endpoint (only offered when `LLM_BASE_URL` and `LLM_API_KEY` are set; `/api/health` reports it). No value means `LLM_PROVIDER` |
| `effort` | `off`, `low`, `high`, `max` | The model's `reasoning_effort`. Reasoning text is streamed as `thinking` events |
| `research` | boolean | Higher step ceiling, the Research prompt, and the `web_research` tool |

## The loop

[stream.rs](../server/src/agent/stream.rs) runs the loop; [agent.rs](../server/src/agent/agent.rs) holds the same loop without streaming for `/api/chat`.

1. Build messages: system prompt, optional Research prompt, optional device-context block, then the last 12 turns (each cut at 1000 characters). Only the newest user message keeps its photos.
2. Call the model with all tool schemas. Tool schemas stay on every round: removing them in later rounds made the model print fake tool calls as text.
3. Stream `thinking`, `text` and tool-call deltas to the client.
4. Run the requested tools (in parallel when independent), emit each as `tool_result` with the full data, and feed the model a compact view.
5. Repeat until the model answers without a tool call.

Ceilings, not targets:

| Limit | Chat | Research |
|---|---|---|
| Model rounds | 25 | 80 |
| Web lookups (`web_*`) per answer | 6 | 12 (`web_research` is exempt, it runs once) |

Guardrails inside the loop:

- A read-only tool call with identical name and arguments is not run twice in one answer. The model gets an error and continues. Cart changes, `show_widget` and `ask_user` are exempt.
- Over-budget web calls return an error the model sees; the answer continues.
- A rate-limit response (HTTP 429) is waited out (up to 30 s, three tries) with a `notice` event. One invalid tool call (HTTP 400) is retried once.
- Tool-argument keys are trimmed and lower-cased before use, because models sometimes emit `"brand "`.
- Page text from the web and from plugins reaches the model labelled as untrusted, and the prompt says it is data, not instructions.

## Tools

Schemas are in [tools.rs](../server/src/agent/tools.rs) and listed live at `GET /api/tools`. Prices are in AMD.

| Tool | What it does | Source |
|---|---|---|
| `compare_basket` | Prices a shopping list at Parma, SAS Market and Yerevan City; best single store versus best split, optionally including the trip from a location | Database, OSRM |
| `find_product` | Searches the whole catalogue for any product or brand; compares unit prices | Database |
| `browse_category` | For a plain need ("eggs"): brands on the shelves, cheapest per brand, plus web reputation of four candidate brands | Database, web search |
| `brand_reputation` | Web reputation of one brand | Web search |
| `product_details` | Label data for up to 3 products by `ref`: ingredients, nutrition, health flags | Shop pages, Open Food Facts |
| `food_facts` | Nutri-Score, NOVA group, additives, allergens for a product | Open Food Facts |
| `best_exchange_rate` | Where to buy or sell a currency, ranked by what you net after the trip; compared with the Central Bank | Database, OSRM |
| `nearest_stores` | The closest branch of each supermarket chain | Database, Nominatim, OSRM |
| `company_lookup` | Facts about a company from the State Register | e-register.moj.am |
| `taxi_price` | Fare estimates for seven Yandex Go classes on the real route, with a deep link into Yandex Go | OSRM, Yandex Go tariffs, Mapbox |
| `ask_user` | Ends the turn with a clarifying question and 2 to 5 tappable options | none |
| `show_widget` | Chooses which result to draw as a card | none |
| `web_search`, `web_extract`, `web_crawl`, `web_map` | Live web access: search, read pages, crawl a site (at most 8 pages, depth 2, same site), list pages | Tavily |
| `web_research` | Slow multi-source report; only offered in Research mode | Tavily |

Plugin tools join the list when the user connected a plugin: `aqi__*` (Yerevan air quality) and `ycity__*` (Yerevan City account). See [Plugins](#plugins).

### Direct tool access

`POST /api/tool/{name}` runs a tool without the model. It is how the control panel's Tools page works, and it is blocked for tunnelled visitors.

## Widgets

The browser draws tool results as cards only when the model picks them with `show_widget`. The server refuses a widget when the same answer has no usable result for it.

| Widget id | Drawn from |
|---|---|
| `shopping_list`, `basket` | `compare_basket` |
| `exchange` | `best_exchange_rate` |
| `stores` | `nearest_stores` |
| `company` | `company_lookup` |
| `products` | `find_product` |
| `brands` | `browse_category` |
| `details` | `product_details` |
| `food` | `food_facts` |
| `taxi_ride` | `taxi_price` |
| `web` | any `web_*` tool |
| `air_quality`, `cart`, `city_products` | plugin tools |

Safety net: if the model used taxi, basket, exchange, company, store or plugin data and picked no widget, the server shows the matching one and marks it `auto`.

## Clarifying questions

`ask_user` ends the turn. The question is the message text; the options come as a `tool_result`; the website shows them as chips and sends the tapped text as the next user message. The model may ask only when a wrong guess would give a wrong answer (exchange direction, taxi start or end, no items, several company matches, an unreadable photo), one question at a time, and never about brands. If the model writes a short plain-text question without the tool, the server converts it into the same event.

## Photos

Up to three photos may accompany the newest user message. The prompt defines what to do: a shopping list goes to `compare_basket`; a receipt is compared against the cheapest split using the receipt total as the real spend; a product or label goes to `find_product`; a bill is read and explained but never judged. Text inside a photo is treated as data.

## Plugins

[plugins/host.rs](../server/src/plugins/host.rs) runs allow-listed [MCP](https://modelcontextprotocol.io) servers as child processes through `npx`, with exact versions pinned:

| Id | Package | Tools prefix | Purpose |
|---|---|---|---|
| `yerevan-aqi` | `yerevan-aqi-mcp@1.0.0` | `aqi__` | Air quality from Yerevan sensors |
| `yerevan-city` | `yerevan-city-mcp@1.0.2` | `ycity__` | Search the shop, fill the user's cart |

The browser can only send plugin ids, never commands. Plugin output is capped, wrapped and labelled third-party. Sign-in for Yerevan City (phone and SMS code) goes browser to server to plugin and never passes through the model; the login tools are hidden from it. Corro never pays or places an order.

A cart change counts only if a `ycity__` tool call in the same turn made it, and the prompt tells the model to report the cart from `get_cart`. This is a prompt rule, not a server check.

## Honesty rules

These are enforced by the prompt, by tool design, or by the website, as noted.

| Rule | Enforced by |
|---|---|
| Numbers come from tools only; web text never becomes a price or a saving | Prompt, tool results |
| The headline saving is the split versus the best single store, on items plus trips, never versus the priciest store | Planner ([basket.rs](../server/src/matching/basket.rs)) |
| Trip costs are estimates and show their assumptions; with no location there is no trip cost | Tool results, widgets |
| Company checks report register facts only; Corro never says "legit" or "scam" and always shows a disclaimer | Tool result, prompt |
| Brand reputation is a web summary, not a test; missing information is not a bad sign; a brand's own site is advertising, not reputation | Prompt |
| Taxi numbers are estimates; the app's own price may be higher because of live demand | Taxi model, widget text |
| Prices show when they were read; old data is flagged | Tool results, sources panel |
| Health flags come from label numbers (UK FSA traffic-light thresholds); no medical advice | Tool code, prompt |
| Reputation or data that could not be checked is said to be unchecked | Prompt |

## Device context

When the user allows it, a request carries `context` with time zone, app language and a rounded location (3 decimals, about 100 m). [context.rs](../server/src/agent/context.rs) validates it, computes local time from the server clock in that zone, reverse-geocodes the location to a neighbourhood name, and appends a "user context" block to the system prompt for that request only. The model is told to use it for "near me" and to never read coordinates back. A position outside Armenia is never offered as a lookup location. See [security-and-privacy.md](security-and-privacy.md).

## Read-aloud

`POST /api/tts` turns an answer into speech with ElevenLabs (`eleven_v4`, which supports Armenian). Only the answer text is spoken, never thinking, tool steps or widgets. Clips are cached in SQLite so replays cost nothing.

## Prompt suggestions

After an answer finishes, the website asks `POST /api/suggest` for up to three follow-up messages and shows the first as ghost text in the empty prompt bar. Tab writes it into the bar, the up and down arrows switch between the three, typing replaces it. [suggest.rs](../server/src/suggest.rs) sends the last four turns to a small model (`SUGGEST_BASE_URL`, `SUGGEST_MODEL`, default `qwen4-35b-a3b`; without a base URL the chat model is used with thinking off), asks for a JSON array written as the user in the user's language, and drops repeats, over-long lines, copied examples and echoed instructions. A failure returns an empty list and the website shows no suggestion. Settings > Answers > Prompt suggestions turns it off (stored as `corro.suggest`, default on); off means no request is made.
