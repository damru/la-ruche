---
description: 'The vitrine (site/) published on GitHub Pages must stay in sync with what the product actually delivers, and its screenshots with the visual baselines.'
applyTo: 'site/**'
---

# Vitrine (site/) rules

`site/` is the project showcase, built with VitePress and published to
`https://damru.github.io/la-ruche/` by `.github/workflows/pages.yml`.

## Content honesty

- The vitrine announces only what is `✅ delivered` in `docs/EPICS.md`
  (backend + frontend on the real API). A feature appears in the "planned"
  section only when its specification exists, and never reads as available.
- When a delivered story changes what the vitrine announces (feature,
  role, legal coverage, install flow), update `site/` content **in the same
  PR** as the delivery, like the foundational docs.
- Measured numbers only (delivered modules, version, licence) — never
  invented metrics.

## Screenshots pipeline

- `site/public/screenshots/*.webp` are **derived binaries**: regenerate them
  only with `npm --prefix site run captures` (reads the CI baselines in
  `frontend/e2e/visual/`, crops to a viewport window, WebP q80). Never edit
  or hand-craft them.
- The PNG baselines themselves are CI-only (see
  `visual-regression.instructions.md`). After a `chore(visual)` capture
  commit lands on `main`, the site WebP are stale: run the captures script
  and commit the result as its own `chore(site)` commit, never mixed with
  code.

## Build constraints

- `base: '/la-ruche/'` is mandatory under Pages — internal links go through
  Markdown links or `/#anchor` router paths, never hard-coded absolute
  paths (they miss the base and 404 in production).
- `npm --prefix site run build` must pass before pushing; `node_modules/`
  and `.vitepress/dist/` stay out of git.
- Theme features are not assumed: verify what VitePress actually renders
  (grep the `dist/` output) before writing CSS against it — the
  `#light`/`#dark` image suffix is a home-made two-rule pattern, not a
  VitePress feature.
