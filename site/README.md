# Sanad Arc official site

Static landing page (`index.html`, no build step): hero with the owner
logo, features, honest screenshots placeholder, documentation links,
and downloads (web app live now; desktop coming soon until the first
signed Tauri release; mobile planned). English default with an
Arabic (RTL) toggle; all strings in `data-en`/`data-ar` pairs.

## Deploy path (GitHub Pages)

The web app currently publishes at
https://osamasanad2.github.io/sanad-arc/ from the Pages workflow.
To publish this site without disturbing the app, either:

1. **Recommended:** copy `site/` into the Pages artifact under a
   `site/` subfolder in the existing Pages workflow, giving
   https://osamasanad2.github.io/sanad-arc/site/ — requires editing
   `.github/workflows/pages.yml` (blocked until the GitHub App gets
   workflows permission, SA-008), or
2. Serve `site/` from a `gh-pages` branch subfolder, or
3. Point a custom domain at a separate static host serving `site/`
   (owner decision: domain + cost).

Until one is chosen by the owner/coordinator, this folder is the
source of truth and can be opened locally as a file.
