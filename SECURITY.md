# Security Policy

Sanad Arc is at the initial repository/bootstrap stage. No production application or security controls have been implemented yet. The rules below guide development; they are not a certification or claim of current product security.

## Reporting a vulnerability

Do not publish exploit details, credentials, customer data, or sensitive project files in a public issue. If GitHub private vulnerability reporting is enabled for this repository, use that channel. Otherwise contact the repository owner privately through an established channel. No security email address is designated in this repository.

## Secrets and environment

- Never commit credentials, tokens, private keys, production data, or `.env` files.
- Keep secrets in an approved secret manager or local environment, never in source or agent handoff records.
- `.env.example` may document variable names and safe placeholders only; it must not contain usable credentials.
- Do not print secrets in terminal output, logs, screenshots, or issue/PR content.
- Keep local AWS configuration and credentials outside version control.

## Tenant and authorization boundaries

Planned backend work must scope every data operation by organization/tenant and project, enforce authorization at the service boundary, and test cross-tenant denial. Client-side filtering is not an authorization boundary. Do not log private project content unnecessarily.

## Secure development

- Choose secure defaults and least privilege for services and integrations.
- Review dependency provenance, maintenance, licensing, and known vulnerabilities before adoption.
- Keep external AI, CAD, geometry, and simulation systems behind explicit adapters and treat their output as untrusted until validated.
- Do not treat an AI proposal as an engineering approval.
- Review staged paths before every commit; `.gitignore` is not a substitute for checking staged content.

## Current status

Authentication, tenant isolation, authorization, dependency scanning, and runtime protections are planned work and are not implemented in this bootstrap repository.
