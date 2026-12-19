# Contributing to Corro

Thanks for looking. Corro is a personal project released under the [PolyForm Noncommercial License](LICENSE); contributions are welcome under the same terms.

## Before you start

1. Read [docs/architecture.md](docs/architecture.md) for the shape of the system and where each feature lives.
2. Set up and run it with [docs/development.md](docs/development.md#quick-start). No paid key is needed.
3. For anything larger than a fix, open an issue first so the direction can be agreed. [docs/design-decisions.md](docs/design-decisions.md) lists choices that were made on purpose.

## Making a change

- Keep changes focused: one idea per pull request.
- **Do not add comments to code.** Put intent in names, types and tests, and the reasoning in `docs/`.
- Match the code around yours. Do not reformat files you are not changing.
- Add or update tests for server behaviour (`cd server && cargo test`). Scrapers are tested against saved pages in `server/tests/fixtures`.
- Check the website with `npx tsc --noEmit` and by using it in a browser, in all three languages if you touched copy.
- Update the documentation page that describes what you changed, and `.env` documentation in [docs/configuration.md](docs/configuration.md) and `important.env.example` if you add a variable.

## Guidelines that protect users

- **Numbers come from tools.** Never let the model produce a price, rate or saving; see [docs/agent.md](docs/agent.md#honesty-rules).
- **Be polite to data sources.** Check `robots.txt`, keep one request per second per host, and do not evade blocking.
- **Never log or store what a user types**, and never put keys in code, docs, issues or screenshots.
- **Label estimates as estimates** and show their assumptions.

## Commit messages

A short imperative summary line, then a paragraph on what changed and why when it is not obvious.

## Reporting bugs and security problems

Use GitHub issues for bugs: say what you did, what you expected and what happened, and include the log lines from the control panel if relevant (they never contain user text). For a security problem, contact the repository owner privately instead of posting details publicly.
