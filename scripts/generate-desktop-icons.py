#!/usr/bin/env python3
"""Generate Tauri app icons from the owner-supplied logo.

The logo source of truth is the base64 PNG embedded in
apps/web/src/shell/LogoMark.tsx (SA-031, exact owner artwork).
Icons are binary, so CI regenerates them with this script before
`tauri build` instead of relying on committed binaries alone.
Requires Pillow (pip install pillow).
"""
import base64
import io
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LOGO_TSX = ROOT / "apps/web/src/shell/LogoMark.tsx"
OUT = ROOT / "apps/desktop/src-tauri/icons"


def main() -> int:
    try:
        from PIL import Image
    except ImportError:
        print("Pillow required: pip install pillow", file=sys.stderr)
        return 1
    text = LOGO_TSX.read_text(encoding="utf-8")
    match = re.search(r"LOGO_PNG_BASE64\s*=(.*?);", text, re.S)
    if not match:
        print("LOGO_PNG_BASE64 not found", file=sys.stderr)
        return 1
    b64 = "".join(re.findall(r"'([^']+)'", match.group(1)))
    logo = Image.open(io.BytesIO(base64.b64decode(b64))).convert("RGBA")
    # Pad to square on transparency, then upscale for icon sizes.
    side = max(logo.size)
    square = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    square.paste(logo, ((side - logo.width) // 2, (side - logo.height) // 2))
    OUT.mkdir(parents=True, exist_ok=True)
    for name, size in [("32x32.png", 32), ("128x128.png", 128),
                       ("128x128@2x.png", 256), ("icon.png", 512)]:
        square.resize((size, size), Image.LANCZOS).save(OUT / name)
    square.resize((256, 256), Image.LANCZOS).save(
        OUT / "icon.ico",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64),
               (128, 128), (256, 256)])
    try:
        square.resize((512, 512), Image.LANCZOS).save(OUT / "icon.icns")
    except Exception as exc:  # icns needs specific sizes on some Pillow builds
        print(f"icon.icns skipped: {exc}", file=sys.stderr)
    print(f"icons written to {OUT} from {logo.size} logo")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
