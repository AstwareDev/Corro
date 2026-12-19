# Corro web app

Next.js 16 (React 19, Tailwind 4) single-page client for the Corro API. It has no server-side data fetching and no accounts: chats, tracked baskets and settings live in the browser.

```bash
pnpm install
pnpm dev        # http://localhost:3000
pnpm build      # production build
pnpm lint       # eslint
npx tsc --noEmit
```

It talks to the Rust API at `http://localhost:4000`. Point it elsewhere with `NEXT_PUBLIC_API_URL` (baked in at build time), and set `NEXT_PUBLIC_SITE_URL` to the real address when you deploy (used for SEO tags and the sitemap).

## Layout

```
src/app/          the page, layout, SEO files, private /calibrate page, design tokens (globals.css)
src/components/   App (root state), Composer, MessageView, Markdown, ToolTrace, SourcesPanel, dialogs, Mascot
  cards/          result cards and the shared design kit (kit.tsx), logos
  widgets/        widgets the model chooses: taxi, shopping list, food, air quality, Yerevan City
src/lib/          API client, chat and savings storage, sources logic, i18n (en, ru, hy), device context
src/mascot/       dependency-free SVG and spring-physics mascot engine
public/           logos, flags, taxi car images, PWA icons
```

A file-by-file map is in [architecture.md](../docs/architecture.md#code-map-web). The streaming protocol the app consumes is described in [api.md](../docs/api.md#post-apichatstream), and how to add a widget or language is in [development.md](../docs/development.md#extending-corro).

Design rules: white surfaces, hairline borders, no gradients, status as a coloured word rather than a pill, real logos, and every string in English, Russian and Armenian.
