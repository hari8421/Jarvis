# Jarvis avatar

The avatar is a locally generated vector illustration — no external image service was used.

| File | Use |
| --- | --- |
| `jarvis-avatar.svg` | Source of truth; crisp at any size |
| `jarvis-avatar.png` | 1024×1024 raster export of the vector illustration for UI/profile displays |
| `jarvis-cinematic.jpg` | Cinematic photorealistic red-and-gold assistant portrait used by the dock, dashboard, and avatar figure |
| `../icons/icon.icns` | macOS app icon |
| `../icons/icon.ico` | Windows app icon |
| `../icons/128x128.png`, `../icons/128x128@2x.png`, `../icons/32x32.png` | Tauri icon set |
| `../icons/tray-icon.png` | Monochrome menu-bar/tray icon |

The current design is an original red-and-gold armored helmet with glowing white eyes and a blue arc reactor — an Iron Man–inspired look, drawn locally rather than copied from any official artwork.

Color palette: armor red `#e4232b` / `#a20d18`, gold `#ffcc55` / `#d48a14`, dark background `#1a0809` / `#050305`, reactor ice `#bdf6ff`.

The same artwork is copied to `apps/desktop/src/assets/` for the dock and walking avatar. App icons in `../icons/` are a separate monochrome HUD mark and were not changed.

To regenerate raster sizes:

```bash
python3 - <<'PY'
from PIL import Image
src = Image.open('jarvis-avatar.png').convert('RGBA')
for size in (32, 64, 128, 256, 512):
    src.resize((size, size), Image.Resampling.LANCZOS).save(f'../icons/icon-{size}x{size}.png')
PY
```
