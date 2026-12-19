# Data

<p align="center"><img src="diagrams/data-pipeline.svg" alt="Sources feed three refresh schedules into one database, which the matcher and API read" width="100%"></p>

Everything the agent knows about prices, rates and places is in one SQLite file, `server/data/corro.db`, created on first start. It is public data only. Scrapers write it on a schedule; the API reads it. The file is not committed (it is git-ignored) and can be rebuilt by running the scrapers.

## Sources

| Source | What is read | How | Cadence |
|---|---|---|---|
| [parma.am](https://parma.am) | Product catalogue (name, price, shelf unit price) | Category pages, HTML | Every 3 days |
| [sas.am](https://sas.am) | Product catalogue | Server-rendered leaf category pages, HTML | Every 3 days |
| [yerevan-city.am](https://yerevan-city.am) | Product catalogue | The shop's public JSON API | Every 3 days |
| [rate.am](https://rate.am) | Buy and sell quotes of banks and exchange points, by currency and channel | Embedded page data | Every 3 hours |
| Central Bank of Armenia | Official daily rates | Public SOAP service (`api.cba.am`) | Every 3 hours |
| Store locations | Branches of the three chains (coordinates, hours) | Each shop's own location data | Weekly |
| rate.am provider pages | Branches of banks and exchange points (address, phone, coordinates, hours) | Provider pages | Weekly |

Live lookups outside the schedule, each cached:

| Lookup | Cache | Purpose |
|---|---|---|
| State Register (e-register.moj.am) | 24 h in `company_cache` | `company_lookup` |
| Product pages and Open Food Facts | 7 days in `product_details` | Label details, health data |
| Nominatim (OpenStreetMap) | Forever in `geo_cache` | Geocoding and reverse geocoding |
| OSRM public server | Not cached | Driving distances and routes |
| Yandex Go tariff pages | 24 h in `web_cache` (built-in copy on failure) | Taxi base rates |
| Mapbox Directions | Not cached | Live-traffic duration for taxi (needs `MAPBOX_TOKEN`) |
| Tavily | Search 7 days, pages and research 24 h in `web_cache` | Web tools |

Carrefour is not scraped: its robots.txt disallows catalogue pages. Yandex ride prices are not scraped either; see [design-decisions.md](design-decisions.md).

### Scraping etiquette

The scraper client ([http.rs](../server/src/http.rs), [config.rs](../server/src/config.rs)) identifies itself with a descriptive user agent, waits 1 second between requests to the same host, retries politely, and keeps what it has when a page fails (some SAS pages answer HTTP 500). Sources were chosen after checking `robots.txt`.

## Refresh jobs

Defined in [jobs.rs](../server/src/jobs.rs). Jobs run inside the server process.

| Job | Every | Lane |
|---|---|---|
| `rateam` | 3 h | own |
| `cba` | 3 h | own |
| `branches` | 7 days | own |
| `orgbranches` | 7 days | own |
| `yerevancity`, `parma`, `sas` | 3 days | shared `stores` lane |

- The three catalogue crawls share one lane, so only one runs at a time and a long crawl never delays the 3-hour rate refresh. All other jobs are independent.
- A failed job retries after 30 minutes, not after its full interval.
- Run history is stored in `job_runs` (last 300). After a restart a job runs only if it is due; with no history, the newest `scraped_at` in its table decides.
- "Run now" in the control panel works even when the scheduler is off. `corro serve` has no scheduler; `corro up` and `corro schedule` do.
- A full catalogue crawl takes minutes to tens of minutes (Yerevan City a few minutes, Parma and SAS roughly 20 to 30 minutes at one request per second).

Run a scraper once by hand: `corro scrape <parma|sas|yerevancity|rateam|cba|branches|orgbranches> [category-slug ...]`.

## Schema

Created by [db.rs](../server/src/db.rs). Small migrations run at open.

| Table | Key | Content |
|---|---|---|
| `products` | `store, store_id` | name, category, price (AMD), `qty` and `unit` (`L`, `kg`, `pc`), `unit_price`, fat percent, url, `scraped_at` |
| `rates` | `provider, kind, currency, channel` | latest buy and sell, `updated_at` from the source, `scraped_at` |
| `rate_snapshots` | none | every scrape of `rates`, for trends |
| `cba_rates` | `currency, date` | official Central Bank rate |
| `branches` | `store, branch_id` | supermarket branches: coordinates, hours, phone |
| `org_branches` | `provider, kind, branch_id` | bank and exchange-point branches, with structured opening hours |
| `geo_cache` | `query` | geocoding results, also reverse lookups keyed `rev:lat,lon` |
| `company_cache` | `id` | State Register company JSON |
| `product_details` | `store, store_id` | label details JSON |
| `web_cache` | `key` | web tools, tariffs, the Yerevan boundary, Yerevan City product cards |
| `tts_cache` | `key` | read-aloud audio clips (newest 300 kept) |
| `taxi_quotes` | autoincrement | real prices users reported: class, kilometres, minutes, base fare, price, hour, weekday, traffic |
| `job_runs` | autoincrement | job history shown in the control panel |

A product row's `scraped_at` is what answers show as "prices as of".

## Product matching

The same product is named differently in every shop, in Armenian, Russian and Latin script, with brands spelled differently. Matching is deterministic and runs at query time in [matching/](../server/src/matching); the model only names what the user wants.

1. **Size and unit price.** [units.rs](../server/src/units.rs) parses pack size (ml, l, g, kg, count) and fat percentage from the name and computes the unit price in AMD per litre, kg or piece. When a shop prints its own unit price on the shelf and it disagrees with the name by more than 15 percent, the shelf price wins (one shop lists a 450 ml pack under a "1 l" name).
2. **Staple types.** About 30 staples (milk, bread, eggs, oil, rice, sugar, chicken, potatoes, and so on) have aliases in three languages, leading-word stems, exclusions and a minimum pack size ([types.rs](../server/src/matching/types.rs)). Some shops put the adjective first, so two-part types look for the stem in either of the first two words.
3. **Brand key.** A phonetic consonant skeleton makes "Մարիաննա", "Marianna" and "Марианна" the same key ([text.rs](../server/src/matching/text.rs)). Brands are read from the guillemets («») shops use.
4. **Free text.** [freetext.rs](../server/src/matching/freetext.rs) searches the whole catalogue (about 55,000 products): the catalogue is tokenised once into a shared vocabulary at boot (a couple of seconds), then each query takes tens of milliseconds. It handles cross-script transliteration, Armenian inflection and store abbreviations; "-ով" ("with X") is demoted. The model supplies the query and the same words in Armenian and Russian.
5. **Sanity filters.** Catalogue typos are real ("450 kg" salt at 2 AMD per kg), so unit prices below 25 percent of the type median and absurd pack sizes are dropped.
6. **Piece-priced goods** (eggs) use unit `pc`: quantity is the count, the unit price is AMD per piece.

### Basket planner

[basket.rs](../server/src/matching/basket.rs) prices each item at each store, then evaluates every subset of stores. Every option, including a single store, is charged its own trip cost through a `TripCost` function; the split is only chosen if its saving beats the extra trip. Output includes the stores that stock everything, the stores that miss items, the cheapest split with what to buy where, and `saving_vs_best_single_store_amd`, the only headline saving Corro shows.

## Exchange ranking

[rates.rs](../server/src/rates.rs) finds the best quotes and the market median and compares them with the Central Bank rate. [exchangeplan.rs](../server/src/exchangeplan.rs) adds places: for each provider that quotes, the nearest branch that is open now (Yerevan time) is used; closed places are never recommended, though they still appear with `open_now: false`. Routing is computed for the 12 best rates plus the 5 closest open places. Ranking is by *net* amount: what you receive after the trip (selling) or pay including the trip (buying).

Reality check built into the answers: for dollars and euros the spread between providers is tiny (a few tenths of a percent), so for ordinary amounts the nearest open place often wins once the trip is counted. Corro says so rather than promising large savings.

## Trip cost

[trip.rs](../server/src/trip.rs) estimates what it costs to get somewhere. All numbers are stated assumptions and shown next to every trip figure.

| Mode | Assumption |
|---|---|
| walk | free; used for legs up to 1 km in `auto` mode |
| bus | `BUS_FARE_AMD` per leg (default 150) |
| car | fuel at an assumed AMD per km |
| taxi | the taxi model below, Start class, typical demand factor `TAXI_TYPICAL` (default 1.3) |
| auto | walk for legs up to 1 km, otherwise bus |

Distances come from OSRM; if it is unreachable they fall back to straight-line distance times 1.35 and the result says `distance_source: "estimate"`. Only the nearest branch of each chain is used, and stock is assumed chain-wide.

## Taxi model

[taxi.rs](../server/src/taxi.rs). Yandex Go has no public price API, and its published rates are base fares: the real price adds a live demand surcharge. The model therefore is:

```
price = minimum (covers 1 km and 2.5 min)
      + city km x city rate + suburb km x suburb rate + minutes x minute rate
      rounded to 100, then x demand factor
```

- Seven classes with the names Yandex Go shows: Start, Comfort, Comfort+, Electro, Business, Premier, Minivan. Rates are read from the public tariff pages and cached for 24 hours, with a built-in copy if the read fails.
- Kilometres inside and outside Yerevan are split using OSM's city boundary on the real OSRM route, because the suburb rate is higher.
- Minutes use live traffic when `MAPBOX_TOKEN` is set (Armenia is on Mapbox's traffic coverage list); otherwise free-flow time, and the answer says there is no live traffic data.
- The demand factor starts as a prior measured from real rides in the lowest demand tier and is shrunk toward the median, 20th and 80th percentile of real prices reported through `POST /api/taxi/quote`. The estimate is labelled `prior`, `blended` or `calibrated` depending on how many real quotes exist.
- With `YANDEX_TAXI_CLID` and `YANDEX_TAXI_APIKEY` (official credentials) the official price API supplies exact class prices and arrival times and the estimate is bypassed.
- The result always includes a Yandex Go deep link, so the user can see Yandex's own live price.

## Company lookup

[company/eregister.rs](../server/src/company/eregister.rs) searches the State Register by name (Armenian or exact Latin), tax id or registration number, reads the company page and derives plain signals (status, restriction flag, age under 12 months, stale beneficial-owner declarations). When a name matches many companies, details are returned only for an exact name or at most three hits. The register proves a company exists; it does not prove it is honest, so the tool reports facts and a fixed disclaimer, never a verdict.

## Health data

[details.rs](../server/src/details.rs) reads a product's label from the shop's own page (ingredients and per-100 g numbers when the shop publishes them). [foodfacts.rs](../server/src/foodfacts.rs) adds Open Food Facts data by barcode: Nutri-Score, NOVA group, additives, allergens. Health flags apply the UK Food Standards Agency traffic-light thresholds to per-100 g values (per 100 ml for drinks). Coverage of Armenian goods is uneven, so results carry `label_data: "partial" | "none"` and the model says when data is missing.

## Resetting or rebuilding data

Delete `server/data/corro.db` (with the server stopped) and run `corro up`: the schema is recreated, and jobs with no history run immediately. Catalogue crawls take a while, so run `corro scrape rateam`, `corro scrape cba` and the store scrapers by hand when you want data fast.
