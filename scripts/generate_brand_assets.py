#!/usr/bin/env python3
"""
Single source-of-truth generator for ALL SOLARIS brand assets.
Produces identical emblem geometry across:
  - docs/assets/solaris-logo.svg (transparent icon SVG)
  - public/solaris-logo.svg (app webview SVG)
  - docs/assets/solaris-icon.png (512x512 transparent icon PNG)
  - docs/assets/social-preview.png (1280x640 GitHub social preview banner)
  - src-tauri/icons/{32x32,128x128,128x128@2x,icon}.png
  - src-tauri/icons/icon.ico (multi-size 16/32/48/128/256 Windows icon)
  - src/components/SolarisLogo.tsx (React inline emblem component)
"""
import math
import os
import struct
import subprocess
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

def arc_path(cx, cy, r_inner, r_outer, start_deg, end_deg):
    """Build a closed SVG annular sector (crisp precision-cut arc band) path."""
    s = math.radians(start_deg)
    e = math.radians(end_deg)
    ox1, oy1 = cx + r_outer * math.cos(s), cy + r_outer * math.sin(s)
    ox2, oy2 = cx + r_outer * math.cos(e), cy + r_outer * math.sin(e)
    ix1, iy1 = cx + r_inner * math.cos(e), cy + r_inner * math.sin(e)
    ix2, iy2 = cx + r_inner * math.cos(s), cy + r_inner * math.sin(s)
    large = 1 if (end_deg - start_deg) % 360 > 180 else 0
    return (
        f"M {ox1:.2f} {oy1:.2f} "
        f"A {r_outer:.2f} {r_outer:.2f} 0 {large} 1 {ox2:.2f} {oy2:.2f} "
        f"L {ix1:.2f} {iy1:.2f} "
        f"A {r_inner:.2f} {r_inner:.2f} 0 {large} 0 {ix2:.2f} {iy2:.2f} Z"
    )

def emblem_paths_svg(fill="#E09F3E"):
    """Exact canonical SOLARIS 3-blade concentric solar aperture paths (viewBox 0 0 512 512)."""
    cx, cy = 256, 256
    parts = []
    # Outer precision ring: 3 balanced 94° arcs separated by 26° radial channels
    for base in (-90, 30, 150):
        parts.append(f'<path d="{arc_path(cx, cy, 134, 174, base, base + 92)}" fill="{fill}"/>')
    # Middle counter-stepped ring: 3 balanced 94° arcs rotated +24°
    for base in (-66, 54, 174):
        parts.append(f'<path d="{arc_path(cx, cy, 80, 114, base, base + 92)}" fill="{fill}"/>')
    # Solid solar core
    parts.append(f'<circle cx="{cx}" cy="{cy}" r="50" fill="{fill}"/>')
    return "\n  ".join(parts)

def build_icon_svg(include_tile=True):
    tile = ""
    if include_tile:
        tile = (
            '<rect x="16" y="16" width="480" height="480" rx="112" ry="112" '
            'fill="#111419" stroke="#2A303D" stroke-width="10"/>\n  '
        )
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">
  {tile}{emblem_paths_svg("#E09F3E")}
</svg>
'''

def build_social_html(icon_svg):
    return f'''<!doctype html>
<html>
<head>
<meta charset="utf-8" />
<style>
  * {{ box-sizing: border-box; margin: 0; padding: 0; }}
  html, body {{
    width: 1280px;
    height: 640px;
    overflow: hidden;
    background: #0E1014;
    font-family: "DejaVu Sans", "Liberation Sans", system-ui, sans-serif;
    color: #E8ECF2;
    position: relative;
  }}
  /* Subtle precision hairline frame */
  .frame {{
    position: absolute;
    inset: 28px;
    border: 1px solid #1E232D;
    border-radius: 6px;
  }}
  /* Subtle corner dot matrix */
  .dots {{
    position: absolute;
    right: 64px;
    bottom: 64px;
    width: 240px;
    height: 120px;
    background-image: radial-gradient(#272E3B 1.6px, transparent 1.6px);
    background-size: 18px 18px;
    opacity: 0.7;
  }}
  .content {{
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 28px;
  }}
  .lockup {{
    display: flex;
    align-items: center;
    gap: 38px;
  }}
  .icon-wrap {{
    width: 158px;
    height: 158px;
    display: flex;
    align-items: center;
    justify-content: center;
  }}
  .icon-wrap svg {{
    width: 158px;
    height: 158px;
  }}
  .wordmark {{
    font-size: 108px;
    font-weight: 700;
    letter-spacing: 0.10em;
    color: #E8ECF2;
    line-height: 1;
  }}
  .divider {{
    width: 720px;
    height: 1px;
    background: #252B37;
  }}
  .subtitle {{
    font-size: 28px;
    font-weight: 400;
    color: #8C95A6;
    letter-spacing: 0.02em;
  }}
  .pills {{
    display: flex;
    gap: 14px;
    margin-top: 4px;
  }}
  .pill {{
    font-family: "DejaVu Sans Mono", monospace;
    font-size: 14px;
    color: #9BA3B4;
    border: 1px solid #262C38;
    background: #14171D;
    padding: 6px 14px;
    border-radius: 4px;
  }}
  .pill.accent {{
    color: #E09F3E;
    border-color: rgba(224, 159, 62, 0.35);
    background: rgba(224, 159, 62, 0.08);
  }}
</style>
</head>
<body>
  <div class="frame"></div>
  <div class="dots"></div>
  <div class="content">
    <div class="lockup">
      <div class="icon-wrap">{icon_svg}</div>
      <div class="wordmark">SOLARIS</div>
    </div>
    <div class="divider"></div>
    <div class="subtitle">YAML-Native, Rust-Powered API Client</div>
    <div class="pills">
      <div class="pill accent">Offline-First</div>
      <div class="pill">Comment-Preserving YAML v1</div>
      <div class="pill">Windows 10 / 11 x64</div>
      <div class="pill">Apache-2.0</div>
    </div>
  </div>
</body>
</html>
'''

def chrome_screenshot(html_content, out_png, width, height, transparent=False):
    with tempfile.NamedTemporaryFile("w", suffix=".html", delete=False) as tf:
        tf.write(html_content)
        html_path = tf.name
    try:
        cmd = [
            "google-chrome",
            "--headless=new",
            "--no-sandbox",
            "--disable-gpu",
            "--disable-dev-shm-usage",
            "--hide-scrollbars",
            f"--window-size={width},{height}",
            f"--screenshot={out_png}",
        ]
        if transparent:
            cmd.append("--default-background-color=00000000")
        cmd.append(f"file://{html_path}")
        subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    finally:
        os.remove(html_path)

def main():
    from PIL import Image

    icon_svg = build_icon_svg(include_tile=True)
    mark_only_svg = build_icon_svg(include_tile=False)

    # 1. Save canonical SVGs
    for rel in ("docs/assets/solaris-logo.svg", "public/solaris-logo.svg"):
        path = os.path.join(ROOT, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            f.write(icon_svg)

    # 2. Render master 512x512 transparent icon PNG directly from canonical SVG
    icon_html = f'''<!doctype html><html><head><style>
      html,body{{margin:0;padding:0;width:512px;height:512px;background:transparent;overflow:hidden;}}
      svg{{width:512px;height:512px;display:block;}}
    </style></head><body>{icon_svg}</body></html>'''
    master_png = os.path.join(ROOT, "docs/assets/solaris-icon.png")
    chrome_screenshot(icon_html, master_png, 512, 512, transparent=True)

    # 3. Generate exact Tauri PNGs + multi-size Windows ICO from master PNG
    master = Image.open(master_png).convert("RGBA")
    icon_dir = os.path.join(ROOT, "src-tauri/icons")
    os.makedirs(icon_dir, exist_ok=True)

    for sz, fname in [(32, "32x32.png"), (128, "128x128.png"), (256, "128x128@2x.png"), (512, "icon.png")]:
        resized = master.resize((sz, sz), Image.Resampling.LANCZOS)
        resized.save(os.path.join(icon_dir, fname), "PNG")

    # Multi-resolution ICO wrapping PNG payloads (16, 32, 48, 128, 256)
    ico_sizes = [16, 32, 48, 128, 256]
    blobs = []
    for sz in ico_sizes:
        buf_path = os.path.join(tempfile.gettempdir(), f"solaris_ico_{sz}.png")
        master.resize((sz, sz), Image.Resampling.LANCZOS).save(buf_path, "PNG")
        with open(buf_path, "rb") as f:
            blobs.append((sz, f.read()))
        os.remove(buf_path)

    offset = 6 + 16 * len(blobs)
    entries = []
    for sz, data in blobs:
        w = 0 if sz >= 256 else sz
        entries.append(struct.pack("<BBBBHHII", w, w, 0, 0, 1, 32, len(data), offset))
        offset += len(data)
    with open(os.path.join(icon_dir, "icon.ico"), "wb") as f:
        f.write(struct.pack("<HHH", 0, 1, len(blobs)))
        for e in entries:
            f.write(e)
        for _, data in blobs:
            f.write(data)

    # 4. Render 1280x640 GitHub Social Preview Banner using the EXACT same canonical SVG emblem
    social_png = os.path.join(ROOT, "docs/assets/social-preview.png")
    chrome_screenshot(build_social_html(icon_svg), social_png, 1280, 640, transparent=False)

    # Remove stale mismatched JPG social preview if present
    old_jpg = os.path.join(ROOT, "docs/assets/social-preview.jpg")
    if os.path.exists(old_jpg):
        os.remove(old_jpg)

    # 5. Update React SolarisLogo.tsx to emit the exact same SVG paths
    react_paths = emblem_paths_svg("var(--accent)").replace("\n  ", "\n      ")
    tsx = f'''import React from "react";

interface SolarisLogoProps {{
  size?: number;
  className?: string;
}}

/**
 * Canonical SOLARIS emblem (generated from scripts/generate_brand_assets.py).
 * Identical across desktop app UI, Windows icon, documentation, and GitHub social preview.
 */
export const SolarisLogo: React.FC<SolarisLogoProps> = ({{ size = 24, className }}) => (
  <svg
    xmlns="http://www.w3.org/2000/svg"
    viewBox="0 0 512 512"
    width={{size}}
    height={{size}}
    className={{className}}
    aria-label="SOLARIS"
  >
    <rect
      x="16"
      y="16"
      width="480"
      height="480"
      rx="112"
      ry="112"
      fill="#111419"
      stroke="#2A303D"
      strokeWidth="10"
    />
      {react_paths}
  </svg>
);
'''
    with open(os.path.join(ROOT, "src/components/SolarisLogo.tsx"), "w") as f:
        f.write(tsx)

    print("Unified brand assets generated successfully!")
    print("  SVG:", "docs/assets/solaris-logo.svg", "public/solaris-logo.svg")
    print("  PNG:", "docs/assets/solaris-icon.png", "docs/assets/social-preview.png")
    print("  Tauri icons:", sorted(os.listdir(icon_dir)))
    print("  React component:", "src/components/SolarisLogo.tsx")

if __name__ == "__main__":
    main()
