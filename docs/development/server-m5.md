# Sanad Server — M5 foundation (SA-049) and deployment options

Status: **local/dev foundation implemented; production deployment is an
owner decision** (paid services / hosting cost / account settings are
owner-gated per AGENTS.md). Nothing here is deployed or billed.

## What exists now (`crates/sanad-server`)

Rust HTTP service (tiny_http, no async runtime), run locally:

```bash
cargo run -p sanad-server
# SANAD_ADDR=127.0.0.1:8787 (default)  SANAD_DATA_DIR=./sanad-data (default)
# SANAD_TOKENS="token:tenant:user:owner,token2:tenant:user2:viewer"
```

Without `SANAD_TOKENS` a loudly-announced local dev token (`dev-token`,
tenant `dev`, role owner) is enabled — localhost only, never expose it.

Endpoints (Bearer token auth; roles owner/editor/viewer):

| Route | Purpose |
|---|---|
| `GET /health` | liveness |
| `GET/POST /api/v1/projects` | list (tenant-scoped) / create |
| `GET/PUT/DELETE /api/v1/projects/{id}` | fetch / save (optimistic `expected_revision` → 409) / delete (owner) |
| `POST /api/v1/projects/{id}/commands` | typed Command Bus batch, server-revalidated, all-or-nothing |
| `GET/PUT /api/v1/projects/{id}/sevc` | fetch / push Design History repository (`expected_head` → 409 on divergence; client merges locally with core three-way merge) |
| `POST /api/v1/projects/{id}/sevc/commit` | commit stored project as a version |
| `GET /api/v1/projects/{id}/sevc/log` | commits + attribution |

Guarantees implemented and tested: tenant isolation (other tenants' projects
are 404, no existence leak), viewer read-only, every payload revalidated by
`sanad-core`, atomic file writes, 32 MiB body cap, JSON error envelope.

Honest limits: static tokens (no accounts/OIDC/passwords), file storage
(PostgreSQL is the planned M5 direction — the store boundary is where the
adapter slots in), permissive dev CORS, no TLS/rate-limiting/backups,
single-mutex concurrency. This is a foundation to build on, not production.

## Deployment options for the owner to choose

Costs below are order-of-magnitude planning ranges, **not quotes** — verify
current pricing before any purchase; no account has been created.

1. **Local / office LAN (free).** Run on the owner's machine or an office
   PC; team on the same network. Zero cost, full control; no remote access,
   uptime/backup is manual. Good for first collaboration trials.
2. **Small VPS (low monthly).** One Linux VM (e.g. Hetzner/Contabo class,
   roughly the price of a coffee or two per month at the small tier) running
   the binary behind a TLS reverse proxy (Caddy). Owner controls data;
   needs domain + basic ops (updates, backups).
3. **Managed PaaS (low–medium monthly, usage-based).** Fly.io / Render /
   Railway class: deploy container, managed TLS, easier scaling; data on
   their volumes/Postgres; cost grows with usage, vendor dependence.
4. **Managed cloud (medium+).** AWS/GCP/Azure container + managed
   PostgreSQL: strongest scaling/compliance story, highest cost and
   operational complexity; justified only at real multi-tenant scale.

Recommended path: 1 now (already works) → 2 when the team needs remote
access → PostgreSQL + real accounts before any public/multi-tenant launch.

## Owner decisions needed before production

- Hosting option above + monthly budget ceiling.
- Domain name and TLS approach.
- Account system (email/password vs Google/Microsoft sign-in) and whether
  tenants are firms with invited members.
- Data residency / backup retention expectations.
- PostgreSQL timing (before or after first remote deployment).
