# Website content and identity

This directory contains Frame's website identity, theme, interface copy, and documentation. It uses Astro (`output: 'static'`) with Svelte 5 islands and the file-based content system retained from Spektral.

Run the commands in this guide from the monorepo's `website/` directory. Published pages stay in `website/src/lib/site/content/docs/`; the ignored root `docs/website/` directory is for working notes.

## Add or edit a documentation page

Create a Markdown file under `content/docs/` with a `.mdx` or `.md` extension.

```markdown
---
title: Example guide
description: A short description for the page header, search, and social preview.
order: 20
sidebar:
  label: Example guide
---

## First step

Write the guide here.
```

The shell renders the page title as H1, so start the body at H2. H2 and H3 headings populate the table of contents. Code fences receive build-time Shiki highlighting (configured in `astro.config.ts`) and copy controls.

Every page needs a useful title and description. Use actual Frame interface labels and verify behavior against the app before documenting it. Avoid promising a codec, platform feature, or output format without checking its current availability.

## URLs and navigation

| Source                              | URL                      |
| ----------------------------------- | ------------------------ |
| `content/docs/index.mdx`            | `/docs`                  |
| `content/docs/installation.mdx`     | `/docs/installation`     |
| `content/docs/(output)/video.mdx`   | `/docs/video`            |
| `content/docs/advanced/example.mdx` | `/docs/advanced/example` |

Parenthesized directories create sidebar groups without adding a URL segment. A group's `_meta.md` contains frontmatter only:

```yaml
---
group:
  label: Output settings
  order: 200
---
```

The group label and order can also be defined in a group's index page. Define them in one place. Pages sort by `order`, then filename; child groups follow the directory's pages. Sidebar order also determines previous and next links.

The root index defines the documentation view:

```yaml
view:
  label: Documentation
  icon: BookOpenIcon
  order: 0
---
```

Reusable components belong outside `content/`. Every supported file there becomes a page except `_meta` files. The registry rejects duplicate routes, invalid metadata, missing view indexes, and reserved slugs.

## Add a native app screenshot

Use paired captures from the current Frame application. Place 2400 × 1600 WebP images at `static/media/docs/<scene>-light.webp` and `static/media/docs/<scene>-dark.webp`.

`DocsScreenshot` is provided automatically to MDX guides via the layout's `components` map, so place it directly next to the instructions it illustrates without adding an import:

```mdx
<DocsScreenshot
	scene="presets"
	alt="Frame Presets inspector showing saved configurations and the custom preset field."
	caption="Save and reuse an output configuration in the Presets tab."
/>
```

The component follows the website theme and loads article images lazily. Its lightbox hydrates as a Svelte island (`client:visible`) and fits the image to the viewport over a dim overlay, with a bare close icon in the screen corner. A FLIP animation moves the image between its thumbnail and fitted view while the overlay fades; reduced-motion preferences skip that movement. Clicking the overlay or pressing Escape closes the image and restores focus. Captions stay in the article, and the lightbox title and description are available to screen readers.

Capture provenance and dimensions are recorded in the [archived screenshot manifest](https://github.com/66HEX/frame/blob/497c40c383d705f58d5deebd4062948e23ffcc9b/docs/screenshot-manifest.json).

Use one to three relevant views in a guide. Describe the visible state in the caption and the useful visual information in the alt text. Check both theme files before referencing a scene. Component markup is excluded from the search text by the build-time search index generator.

## Search, sharing, and navigation

The search index is precomputed at build time (`/docs/search-index.json`) from visible Markdown page titles, headings, and body text, and loaded lazily when search opens. `sidebar.hidden: true` removes a page from navigation, search, and pagination while keeping its direct URL.

The original page source is served at `/docs/raw/<slug>`; the overview uses `/docs/raw/index`. Copy Markdown preserves that source. The page menu can copy Markdown, open the raw source, or open the Frame repository. There are no framework, package-manager, or AI-provider selectors.

The shell preserves the Spektral sidebar and responsive table of contents across Astro View Transitions (`ClientRouter`). Keyboard shortcuts use Command on macOS or Control on other platforms: K opens search, B toggles the sidebar, and Shift+L changes the theme. Theme preference is stored under `frame-theme`.

## Identity and assets

- `site.ts`: product name, canonical URL, descriptions, social links, icons, and browser theme colors.
- `theme.css`: Graphite colors, Inter fonts, shadcn geometry, and shared surfaces.
- `content-ui.ts`: documentation labels, search limits, navigation, page actions, and theme defaults.
- `labels.ts`: shared control labels and copy feedback.
- `assets/`: Frame logo and app icons. See its `NOTICE.md` for provenance.

The landing page lives in `src/pages/index.astro`, `src/components/landing/`, and interactive Svelte islands under `src/lib/features/landing/`.

## Generated endpoints

`/sitemap.xml`, `/llms.txt`, `/docs/search-index.json`, and the documentation routes discover content at build time from `src/content.config.ts` and `src/lib/content/`. `/og` and `/docs/og/<slug>` prerender social images at build time from site metadata and the shared theme. The overview uses `/docs/og/index`.

Run the normal checks after content changes:

```bash
pnpm check
pnpm test
pnpm build
```

The invariant tests catch broken internal documentation links and anchors, missing search entries, stale section registration, and unknown-page handling. The build validates frontmatter, compiles MDX at build time, prerenders endpoints, and prepares `dist/` for Cloudflare Workers Assets.
