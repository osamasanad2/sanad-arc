# Sanad native file formats (SA-057)

Sanad Arc's own extensions, like `.rvt` (Revit) and `.dwg` (AutoCAD):

| Extension | Kind | Contents |
|---|---|---|
| `.sanad` | project | Full Sanad Arc project model |
| `.sanadcomp` | component | One Sanad Component definition (studio parts) |
| `.sanadtour.html` | client tour | Self-contained offline HTML walkthrough for clients; `.html` suffix kept so it opens by double-click in any browser |

## Envelope (`.sanad`, `.sanadcomp`)

UTF-8 JSON, human-inspectable, no lock-in:

```json
{
  "magic": "SANAD-ARC",
  "kind": "project",
  "format_version": 1,
  "app": "Sanad Arc",
  "created_at": "2026-12-29T00:00:00.000Z",
  "checksum_sha256": "<hex SHA-256 of JSON.stringify(payload)>",
  "payload": { }
}
```

- `magic` identifies the format regardless of extension.
- `format_version` gates migration: readers refuse newer versions
  explicitly instead of misreading them.
- `checksum_sha256` is verified on open; a mismatch (corruption or
  tampering) refuses the file with an invalid-file message.
- `payload` for `project` is the Sanad Core project state JSON
  (contract v1 `load_state`); for `component` it is a
  `CustomComponentDef` (name/category/width/depth/height/parts, metres).

## Backward compatibility

Pre-SA-057 `.sanad.json` files (raw project JSON, or `{ "project": … }`)
still open in File > Open Project. New exports always write `.sanad`.

## Implementation

`apps/web/src/shell/sanadFormat.ts` (`encodeSanad` / `decodeSanad` /
`downloadSanad`); wired in `App.tsx` (project export/open) and
`ComponentStudio.tsx` (component export/import). Client tour export in
`clientTour.ts`.
