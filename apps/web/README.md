# apps/web — Sanad Arc Web Shell (Preview)

This directory contains a **static web shell preview only**. It is not implemented
engineering functionality.

## Contents

- React 18 + TypeScript + Vite + Tailwind CSS shell.
- A read-only preview page showing static project placeholder data.
- Vite `base` set to `/sanad-arc/` for GitHub Pages project-site deployment.

## What this is NOT

- Not a connection to the Rust command bus (`crates/sanad-core`).
- Not an engineering editor or calculation capability.
- Not a backend, AI service, database, or secret store.
- Not production engineering functionality.

## Deployment

Deployed through GitHub Actions (`.github/workflows/pages.yml`) to GitHub Pages.
The Vite build output is published under the `/sanad-arc/` project path.

**Note:** GitHub Pages may publish a publicly reachable website even when the
source repository is private, depending on the account plan. Enable Pages only
with owner approval.
