# Jarvis avatar

The avatar is a locally generated vector illustration — no external image service was used.

| File | Use |
| --- | --- |
| `jarvis-avatar.svg` | Source of truth; crisp at any size |
| `jarvis-avatar.png` | 1024×1024 raster export for UI/profile displays |
| `../icons/icon.icns` | macOS app icon |
| `../icons/icon.ico` | Windows app icon |
| `../icons/128x128.png`, `../icons/128x128@2x.png`, `../icons/32x32.png` | Tauri icon set |
| `../icons/tray-icon.png` | Monochrome menu-bar/tray icon |

Color palette: deep navy `#01050a` / `#06131d`, cyan `#35d7f2`, ice `#9bfaff`, soft glow `#1ee9ff`.

To regenerate raster sizes:

```bash
python3 - <<'PY'
from PIL import Image
src = Image.open('jarvis-avatar.png').convert('RGBA')
for size in (32, 64, 128, 256, 512):
    src.resize((size, size), Image.Resampling.LANCZOS).save(f'../icons/icon-{size}x{size}.png')
PY
```
