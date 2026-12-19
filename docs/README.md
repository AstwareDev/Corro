# Corro documentation

Corro is a self-hosted AI agent for everyday tasks in Armenia. A Next.js website talks to one Rust server. The server runs the agent loop, a set of tools, scheduled scrapers and a small SQLite database. The model plans and writes; every number comes from a tool.

This folder is the technical documentation. The [top-level README](../README.md) is the product overview.

## Where to start

| You want to | Read |
|---|---|
| Run Corro on your machine | [development.md](development.md#quick-start) |
| Understand how the pieces fit | [architecture.md](architecture.md) |
| Find the code for a feature | [architecture.md](architecture.md#code-map-server) and [architecture.md](architecture.md#code-map-web) |
| Know what the agent can do and how it is kept honest | [agent.md](agent.md) |
| Know where the data comes from and how it is stored | [data.md](data.md) |
| Call the HTTP API or build another client | [api.md](api.md) |
| Configure keys, ports and the model | [configuration.md](configuration.md) |
| Add a tool, scraper, widget or plugin | [development.md](development.md#extending-corro) |
| Understand what is stored about users and what is exposed publicly | [security-and-privacy.md](security-and-privacy.md) |
| Know why things are built the way they are, and the known limits | [design-decisions.md](design-decisions.md) |

## Repository at a glance

```
Web/        Next.js 16 / React 19 website (chat, widgets, mascot, savings, plugins)
server/     Rust API: agent, tools, scrapers, scheduler, plugin host, control panel
docs/       this documentation, diagrams, screenshots
Branding/   social banners used by the README
```

## Conventions that apply everywhere

- **No comments in source code.** Names, types and tests carry the intent; the reasoning lives in these documents. If something needs explaining, add it here, not as a comment.
- **Honesty over polish.** Anything an answer shows as a number must come from a tool result. Estimates are labelled as estimates (see [agent.md](agent.md#honesty-rules)).
- **One database file, one binary.** No external services are required to run the core product; every optional integration switches itself off when its key is missing.
- **Money is AMD**, shown with the dram sign, and prices always carry the time they were read.

## Diagrams

The diagrams in [diagrams/](diagrams) are plain SVG and render on GitHub:

- [architecture.svg](diagrams/architecture.svg): web app, API, agent, tools, database, scheduler, external services
- [question-flow.svg](diagrams/question-flow.svg): what happens to one question
- [data-pipeline.svg](diagrams/data-pipeline.svg): sources, refresh schedules, database
