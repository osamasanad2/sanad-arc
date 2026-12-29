# Sanad Arc — Logo & Brand Mark (SA-031)

![Logo preview](preview.png)

## Mark: owner-supplied geometric isometric S

The logo is the **exact artwork the owner supplied** (2026-12-29): a clear,
transparent, geometric (not curved) faceted 3D block letter **S** — blue/cyan
outer faces, orange inner faces.

Processing applied to the owner's image only:

- Cropped tightly to the S, excluding all surrounding app UI.
- Black background removed to transparency (connected-background flood with
  edge feathering and fringe un-multiplication, facets preserved).
- Trimmed to the mark and square-padded (4% clearspace).
- Embedded as a 256 px palette-quantized base64 PNG in
  `apps/web/src/shell/LogoMark.tsx` and as a data-URI image in
  `apps/web/public/favicon.svg`, because the coordinator snapshot push is
  UTF-8 text only. The same embedded image backs
  `logo-transparent.svg` / `logo-light.svg` / `logo-dark.svg`.
- Identical on light, dark, and every theme (transparent background);
  legible at 16 px (see preview size row).

Supersedes the SA-027 vector recreation and the SA-024 "Arc Node" mark
(kept in `concepts/` history). Do not redraw or recolor the owner's artwork;
replace only with a new owner-supplied file.

Clearspace: 15% of mark width. Minimum size 16 px.
