# Sanad Arc — Logo & Brand Mark (SA-024)

![Logo concepts and lockups](preview.png)

## Recommended mark: "Arc Node" (Concept 1)

Three concepts were designed (`concepts/`); **Concept 1 — Arc Node** is the
production mark. It is the only one that reads at favicon size (16 px), works
in one colour, and carries all three ideas without decoration:

- **The arch** — a structural span / doorway, drawn as one continuous stroke.
  It is the *Arc*: the element that connects two sides, as Sanad Arc connects
  every discipline on one project model.
- **The S spine** — *Sanad*, one continuous curve inside the arch: a single
  model spine that all disciplines share.
- **The amber node** — a BIM grid/snap node sitting on the arch: the point
  where engineers, disciplines, and (later) AI proposals meet and snap
  together. It is the only warm accent, so the eye lands on the connection.
- **The baseline** (full variant only) — the ground/grid line the arch stands
  on. Dropped in the favicon and title-bar mark for small-size clarity.

Concepts 2 (BIM Cube — isometric model with arch opening) and 3 (Grid S —
orthogonal S on a drafting grid) are kept in `concepts/` as alternates; the
cube reads as a house at small sizes and the grid S loses the arch idea.

The mark is an original geometric construction. It uses no Autodesk or other
third-party assets, shapes, or trade dress.

## Assets

| Asset | Use |
| --- | --- |
| `apps/web/public/favicon.svg` | Browser favicon: mark on rounded deep-navy tile |
| `apps/web/src/shell/LogoMark.tsx` | In-app mark (title bar), `dark` prop for background |
| `docs/brand/logo-light.svg` | Mark for light backgrounds (navy S) |
| `docs/brand/logo-dark.svg` | Mark for dark backgrounds (white S) |
| `docs/brand/concepts/*.svg` | The three design concepts |
| `docs/brand/preview.png` | Rendered preview sheet (concepts + light/dark lockups) |

## Colours

| Role | Colour | Hex |
| --- | --- | --- |
| Arch gradient start | Deep sky | `#0284C7` |
| Arch gradient mid | Sky | `#0EA5E9` / `#38BDF8` (dark bg) |
| Arch gradient end | Teal | `#2DD4BF` |
| S spine / wordmark (light) | Sanad navy | `#0B1F3A` |
| S spine / wordmark (dark) | White | `#FFFFFF` |
| Node accent | Amber | `#F59E0B` |
| Baseline | Slate | `#94A3B8` (light) / `#64748B` (dark) |
| Favicon tile | Navy gradient | `#10294D` → `#0B1F3A` |

## Construction & clearspace

- Canvas 64 × 64. Arch: legs at x = 16 and x = 48, crown radius 16, stroke
  7.5, round caps. S stroke 5, round caps. Node radius 4.6 centred on the
  arch at 45° with a 2-unit ring in the background colour.
- **Clearspace:** keep at least the node diameter (≈ 15% of mark width) free
  on all sides. **Minimum size:** 16 px (favicon); below 24 px use the
  no-baseline variant.
- **Wordmark lockup:** mark left, "Sanad Arc" in a geometric/humanist bold
  sans (app UI font), baseline-aligned to the arch feet; optional tagline
  "ONE MODEL · EVERY DISCIPLINE" in letter-spaced slate caps. In Arabic
  lockups the mark stays unmirrored (it is not directional) and the wordmark
  reads "سند آرك" to its right in RTL layout.

## Don'ts

- Don't recolour the node, stretch the arch, add shadows/outlines, rotate,
  or place the light variant on dark backgrounds (use `logo-dark.svg`).
- Don't redraw the S as a text glyph; use the supplied paths so the mark
  stays identical across web, desktop (Tauri), and print.
