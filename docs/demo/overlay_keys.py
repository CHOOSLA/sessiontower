"""Wrap docs/relay-hero.png and docs/demo.gif in sleek studio terminal chrome
and composite a fast-resume-style on-screen keystroke HUD onto docs/demo.gif.

Detects exact key transition frames from target/vhs-demo/raw-demo.gif by
watching non-animated ROIs (list selection, preview header/body, search box,
modal top border, card 2 header, language badge), so keycaps stay locked at
zero drift even while 3D wordmarks rotate continuously inside the modal.

Usage:
    python docs/demo/overlay_keys.py
"""

from __future__ import annotations

import shutil
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parents[2]
RAW_HERO = ROOT / "target" / "vhs-demo" / "raw-hero.png"
OUT_HERO = ROOT / "docs" / "relay-hero.png"
RAW_GIF = ROOT / "target" / "vhs-demo" / "raw-demo.gif"
OUT_GIF = ROOT / "docs" / "demo.gif"

# Non-animated ROIs in the 1200x720 VHS capture (x0, y0, x1, y1).
ROIS: dict[str, tuple[int, int, int, int]] = {
    "list_sel": (30, 110, 560, 260),
    "preview_hdr": (625, 92, 1165, 132),
    "preview_body": (640, 180, 1150, 620),
    "search_box": (30, 38, 520, 82),
    "search_text": (60, 48, 220, 72),
    "modal_border": (160, 122, 740, 134),
    "card2_hdr": (450, 150, 740, 185),
    "lang_badge": (1115, 38, 1175, 82),
}

# Exact sequence of 22 visible key presses in docs/demo/demo.tape.
EVENTS: list[tuple[str, str, float, int]] = [
    # (label, roi_name, diff_threshold, min_gap_frames)
    ("↓", "list_sel", 1.5, 4),
    ("↓", "list_sel", 1.5, 10),
    ("↑", "list_sel", 1.5, 10),
    ("↑", "list_sel", 1.5, 10),
    ("Ctrl + R", "preview_hdr", 0.5, 10),
    ("PgUp", "preview_body", 2.0, 10),
    ("PgDn", "preview_body", 2.0, 10),
    ("Esc", "preview_hdr", 0.5, 10),
    ("A", "search_box", 4.0, 8),
    ("U", "search_text", 4.0, 2),
    ("T", "search_text", 4.0, 2),
    ("H", "search_text", 4.0, 2),
    ("Ctrl + U", "search_text", 12.0, 10),
    ("Tab", "modal_border", 20.0, 10),
    ("→", "card2_hdr", 10.0, 10),
    ("←", "card2_hdr", 10.0, 10),
    ("Ctrl + L", "lang_badge", 1.5, 10),
    ("Ctrl + L", "lang_badge", 1.5, 10),
    ("Ctrl + L", "lang_badge", 1.5, 10),
    ("Ctrl + L", "lang_badge", 1.5, 10),
    ("Ctrl + L", "lang_badge", 1.5, 10),
    ("Esc", "modal_border", 20.0, 10),
]

HUD_CENTER = (600, 624)
HUD_HEIGHT = 64
HOLD_FRAMES = 10
FADE_FRAMES = 2


@dataclass
class TerminalFrame:
    studio_base: Image.Image
    body_mask: Image.Image
    bezel_overlay: Image.Image
    body_pos: tuple[int, int]

    def wrap(self, body: Image.Image) -> Image.Image:
        out = self.studio_base.copy()
        out.paste(body, self.body_pos, self.body_mask)
        rgba = out.convert("RGBA")
        rgba.alpha_composite(self.bezel_overlay, (0, 0))
        return rgba.convert("RGB")


def pick_font(size: int, mono: bool = False) -> ImageFont.FreeTypeFont:
    candidates = (
        [
            Path(r"C:\Windows\Fonts\CascadiaMono.ttf"),
            Path(r"C:\Windows\Fonts\consolab.ttf"),
            Path(r"C:\Windows\Fonts\segoeuib.ttf"),
            Path("/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf"),
        ]
        if mono
        else [
            Path(r"C:\Windows\Fonts\segoeuib.ttf"),
            Path(r"C:\Windows\Fonts\CascadiaMono.ttf"),
            Path(r"C:\Windows\Fonts\consolab.ttf"),
            Path("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"),
        ]
    )
    for p in candidates:
        if p.is_file():
            return ImageFont.truetype(str(p), size)
    return ImageFont.load_default()


def build_backdrop(width: int, height: int) -> Image.Image:
    """Create a subtle atmospheric midnight-indigo studio backdrop."""
    # Draw low-res radial shade then upscale smoothly for crisp banding-free gradient.
    lw, lh = 160, 104
    base = Image.new("RGB", (lw, lh), (14, 17, 29))  # #0E111D edges
    px = base.load()
    cx, cy = lw * 0.5, lh * 0.44
    max_d = ((lw * 0.58) ** 2 + (lh * 0.62) ** 2) ** 0.5
    for y in range(lh):
        dy = y - cy
        for x in range(lw):
            dx = x - cx
            t = min(1.0, ((dx * dx + dy * dy) ** 0.5) / max_d)
            # Soft curve from #1A2036 center highlight to #0E111D edges
            k = (1.0 - t) ** 1.65
            r = int(14 + (26 - 14) * k)
            g = int(17 + (32 - 17) * k)
            b = int(29 + (54 - 29) * k)
            px[x, y] = (r, g, b)
    return base.resize((width, height), Image.Resampling.BICUBIC)


def build_terminal_frame(body_w: int, body_h: int) -> TerminalFrame:
    """Precompute a 2x-supersampled desktop terminal window chrome frame."""
    s = body_w / 1200.0
    pad_x = round(28 * s)
    pad_top = round(28 * s)
    pad_bottom = round(34 * s)
    title_h = round(38 * s)
    corner_r = round(14 * s)

    win_w = body_w
    win_h = title_h + body_h
    canvas_w = win_w + pad_x * 2
    canvas_h = win_h + pad_top + pad_bottom
    win_x0 = pad_x
    win_y0 = pad_top
    win_x1 = win_x0 + win_w
    win_y1 = win_y0 + win_h

    # Backdrop + soft blurred elevation shadow
    backdrop = build_backdrop(canvas_w, canvas_h).convert("RGBA")
    shadow_layer = Image.new("RGBA", (canvas_w, canvas_h), (0, 0, 0, 0))
    s_draw = ImageDraw.Draw(shadow_layer)
    sh_off = round(10 * s)
    s_draw.rounded_rectangle(
        (win_x0, win_y0 + sh_off, win_x1, win_y1 + sh_off),
        radius=corner_r,
        fill=(5, 7, 13, 185),
    )
    shadow_layer = shadow_layer.filter(ImageFilter.GaussianBlur(radius=round(16 * s)))
    backdrop.alpha_composite(shadow_layer, (0, 0))

    # 2x-supersampled titlebar + window shell
    ss = 2
    ui = Image.new("RGBA", (canvas_w * ss, canvas_h * ss), (0, 0, 0, 0))
    ud = ImageDraw.Draw(ui)
    rx0, ry0 = win_x0 * ss, win_y0 * ss
    rx1, ry1 = win_x1 * ss, win_y1 * ss
    rr = corner_r * ss
    th = title_h * ss

    # Main window backing (Catppuccin Macchiato Base #24273a) so no seam leaks on bottom curve
    ud.rounded_rectangle((rx0, ry0, rx1, ry1), radius=rr, fill=(36, 39, 58, 255))

    # Titlebar fill (Catppuccin Macchiato Crust #181926) with rounded top corners
    ud.rounded_rectangle((rx0, ry0, rx1, ry0 + th + rr), radius=rr, fill=(24, 25, 38, 255))
    # Square off bottom of titlebar cleanly
    ud.rectangle((rx0, ry0 + th, rx1, ry0 + th + rr), fill=(24, 25, 38, 255))
    # 1px hairline divider separating titlebar and terminal body
    ud.line((rx0, ry0 + th, rx1, ry0 + th), fill=(46, 50, 75, 255), width=max(1, ss))

    # Traffic-light dots on left
    dot_d = round(12 * s) * ss
    dot_gap = round(20 * s) * ss
    dot_x0 = rx0 + round(20 * s) * ss
    dot_cy = ry0 + th // 2
    dots = [
        ((255, 95, 86, 255), (224, 68, 62, 255)),     # Red
        ((255, 189, 46, 255), (222, 161, 35, 255)),   # Yellow
        ((39, 201, 63, 255), (26, 171, 41, 255)),     # Green
    ]
    for i, (fill_c, edge_c) in enumerate(dots):
        dx0 = dot_x0 + i * dot_gap
        dy0 = dot_cy - dot_d // 2
        ud.ellipse((dx0, dy0, dx0 + dot_d, dy0 + dot_d), fill=fill_c, outline=edge_c, width=ss)

    # Centered window title `>_ sessiontower`
    title_font = pick_font(round(14 * s) * ss, mono=True)
    title_text = ">_ sessiontower"
    tb = ud.textbbox((0, 0), title_text, font=title_font)
    tw = tb[2] - tb[0]
    th_txt = tb[3] - tb[1]
    tx = rx0 + (win_w * ss - tw) / 2 - tb[0]
    ty = ry0 + (th - th_txt) / 2 - tb[1]
    ud.text((tx, ty), title_text, font=title_font, fill=(147, 154, 183, 255))

    ui_down = ui.resize((canvas_w, canvas_h), Image.Resampling.LANCZOS)
    backdrop.alpha_composite(ui_down, (0, 0))

    # Crisp 1.5px bezel overlay drawn on top of the pasted terminal body
    bezel_hi = Image.new("RGBA", (canvas_w * ss, canvas_h * ss), (0, 0, 0, 0))
    bd = ImageDraw.Draw(bezel_hi)
    bd.rounded_rectangle(
        (rx0, ry0, rx1, ry1),
        radius=rr,
        outline=(54, 59, 84, 255),
        width=max(2, round(1.5 * ss)),
    )
    bezel_overlay = bezel_hi.resize((canvas_w, canvas_h), Image.Resampling.LANCZOS)

    # Precomputed rounded-bottom mask for the terminal body
    mask_hi = Image.new("L", (body_w * ss, body_h * ss), 255)
    md = ImageDraw.Draw(mask_hi)
    # Clear bottom-left and bottom-right corner squares then re-fill with rounded rectangle
    md.rectangle((0, body_h * ss - rr, body_w * ss, body_h * ss), fill=0)
    md.rounded_rectangle((0, body_h * ss - rr * 2, body_w * ss, body_h * ss), radius=rr, fill=255)
    body_mask = mask_hi.resize((body_w, body_h), Image.Resampling.LANCZOS)

    return TerminalFrame(
        studio_base=backdrop.convert("RGB"),
        body_mask=body_mask,
        bezel_overlay=bezel_overlay,
        body_pos=(win_x0, win_y0 + title_h),
    )


def roi_mean_diff(a: Image.Image, b: Image.Image, box: tuple[int, int, int, int]) -> float:
    diff = ImageChops.difference(a.crop(box), b.crop(box)).tobytes()
    return sum(diff) / len(diff)


def load_frames(path: Path) -> tuple[list[Image.Image], float]:
    if not path.is_file():
        raise SystemExit(f"missing raw demo GIF: {path}")
    im = Image.open(path)
    frames: list[Image.Image] = []
    total_ms = 0
    for i in range(im.n_frames):
        im.seek(i)
        frames.append(im.convert("RGB"))
        total_ms += im.info.get("duration", 40)
    avg_fps = im.n_frames / (total_ms / 1000.0)
    return frames, avg_fps


def detect_events(frames: list[Image.Image]) -> list[tuple[int, str]]:
    hits: list[tuple[int, str]] = []
    cursor = 1
    for idx, (label, roi_name, thresh, min_gap) in enumerate(EVENTS):
        box = ROIS[roi_name]
        start = max(cursor, (hits[-1][0] + min_gap) if hits else 1)
        found = None
        for f in range(start, len(frames)):
            d = roi_mean_diff(frames[f - 1], frames[f], box)
            if d >= thresh:
                found = f
                break
        if found is None:
            raise SystemExit(
                f"failed to detect event #{idx + 1} ({label!r}) on ROI {roi_name!r} "
                f"starting at frame {start} (threshold={thresh})"
            )
        hits.append((found, label))
        cursor = found + 1
    return hits


def render_keycap(label: str) -> Image.Image:
    """Render a crisp 2x-supersampled translucent keycap badge."""
    scale = 2
    h = HUD_HEIGHT * scale
    pad_x = 24 * scale
    radius = 15 * scale
    shadow_pad = 12 * scale

    is_single = len(label) == 1
    font_size = (34 if is_single else 26) * scale
    font = pick_font(font_size)

    tmp = ImageDraw.Draw(Image.new("RGBA", (10, 10)))
    if label == "Tab":
        bbox = tmp.textbbox((0, 0), "Tab", font=font)
        tw = bbox[2] - bbox[0]
        icon_w = 22 * scale
        gap = 10 * scale
        w = max(116 * scale, tw + icon_w + gap + pad_x * 2)
    else:
        bbox = tmp.textbbox((0, 0), label, font=font)
        tw = bbox[2] - bbox[0]
        w = 68 * scale if is_single else max(88 * scale, tw + pad_x * 2)

    canvas_w = w + shadow_pad * 2
    canvas_h = h + shadow_pad * 2
    img = Image.new("RGBA", (canvas_w, canvas_h), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)

    x0, y0 = shadow_pad, shadow_pad
    x1, y1 = x0 + w, y0 + h

    # Soft stacked matte drop shadow + slight 3D keycap lip
    draw.rounded_rectangle(
        (x0, y0 + 5 * scale, x1, y1 + 6 * scale),
        radius=radius,
        fill=(8, 10, 16, 130),
    )
    draw.rounded_rectangle(
        (x0, y0 + 3 * scale, x1, y1 + 3 * scale),
        radius=radius,
        fill=(42, 46, 62, 225),
    )
    # Main dark translucent keycap body with crisp matte border
    draw.rounded_rectangle(
        (x0, y0, x1, y1),
        radius=radius,
        fill=(18, 20, 29, 232),
        outline=(255, 248, 228, 78),
        width=2 * scale,
    )

    fg = (255, 250, 238, 255)
    if label == "Tab":
        bbox = draw.textbbox((0, 0), "Tab", font=font)
        tw = bbox[2] - bbox[0]
        th = bbox[3] - bbox[1]
        icon_w = 22 * scale
        gap = 10 * scale
        group_w = icon_w + gap + tw
        gx = x0 + (w - group_w) / 2
        cy = y0 + h / 2
        # Crisp vector right-arrow-to-bar glyph (never depends on font coverage)
        sw = 3 * scale
        draw.line((gx, cy, gx + icon_w - 7 * scale, cy), fill=fg, width=sw)
        draw.polygon(
            [
                (gx + icon_w - 11 * scale, cy - 6 * scale),
                (gx + icon_w - 4 * scale, cy),
                (gx + icon_w - 11 * scale, cy + 6 * scale),
            ],
            fill=fg,
        )
        draw.line(
            (gx + icon_w - 1 * scale, cy - 8 * scale, gx + icon_w - 1 * scale, cy + 8 * scale),
            fill=fg,
            width=sw,
        )
        tx = gx + icon_w + gap - bbox[0]
        ty = y0 + (h - th) / 2 - bbox[1]
        draw.text((tx, ty), "Tab", font=font, fill=fg)
    else:
        bbox = draw.textbbox((0, 0), label, font=font)
        tw = bbox[2] - bbox[0]
        th = bbox[3] - bbox[1]
        tx = x0 + (w - tw) / 2 - bbox[0]
        ty = y0 + (h - th) / 2 - bbox[1]
        draw.text((tx, ty), label, font=font, fill=fg)

    return img.resize((canvas_w // scale, canvas_h // scale), Image.Resampling.LANCZOS)


def apply_alpha(badge: Image.Image, opacity: float) -> Image.Image:
    if opacity >= 0.999:
        return badge
    out = badge.copy()
    alpha = out.getchannel("A").point(lambda v: int(v * opacity))
    out.putalpha(alpha)
    return out


def composite_frames(
    frames: list[Image.Image],
    hits: list[tuple[int, str]],
    frame_chrome: TerminalFrame,
    tmp_dir: Path,
) -> None:
    cache: dict[str, Image.Image] = {}
    for _, label in hits:
        if label not in cache:
            cache[label] = render_keycap(label)

    # Precompute active overlay per frame: (label, opacity)
    active: list[tuple[str, float] | None] = [None] * len(frames)
    for i, (start_f, label) in enumerate(hits):
        next_f = hits[i + 1][0] if i + 1 < len(hits) else len(frames)
        # Keep a tiny gap when two identical keys fire back to back so re-press pops cleanly.
        gap = 2 if (i + 1 < len(hits) and hits[i + 1][1] == label) else 1
        max_end = min(start_f + HOLD_FRAMES + FADE_FRAMES, max(start_f + 1, next_f - gap))
        fade_start = max(start_f + 1, max_end - FADE_FRAMES)
        for f in range(start_f, min(max_end, len(frames))):
            if f < fade_start:
                op = 1.0
            else:
                op = max(0.0, 1.0 - (f - fade_start + 1) / (FADE_FRAMES + 1))
            active[f] = (label, op)

    cx, cy = HUD_CENTER
    for f, base in enumerate(frames):
        item = active[f]
        if item is not None:
            label, op = item
            badge = apply_alpha(cache[label], op)
            rgba = base.convert("RGBA")
            px = int(cx - badge.width / 2)
            py = int(cy - badge.height / 2)
            rgba.alpha_composite(badge, (px, py))
            body = rgba.convert("RGB")
        else:
            body = base
        framed = frame_chrome.wrap(body)
        framed.save(tmp_dir / f"frame_{f:04d}.png")


def encode_gif(tmp_dir: Path, out_gif: Path, fps: float) -> None:
    ffmpeg = shutil.which("ffmpeg")
    if not ffmpeg:
        raise SystemExit("ffmpeg not found on PATH")
    palette = tmp_dir / "palette.png"
    pattern = str(tmp_dir / "frame_%04d.png")
    fps_str = f"{fps:.3f}"

    subprocess.run(
        [
            ffmpeg,
            "-y",
            "-v",
            "error",
            "-framerate",
            fps_str,
            "-i",
            pattern,
            "-vf",
            "palettegen=max_colors=256:stats_mode=diff",
            str(palette),
        ],
        check=True,
    )
    subprocess.run(
        [
            ffmpeg,
            "-y",
            "-v",
            "error",
            "-framerate",
            fps_str,
            "-i",
            pattern,
            "-i",
            str(palette),
            "-lavfi",
            "paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle",
            str(out_gif),
        ],
        check=True,
    )


def wrap_hero() -> None:
    if not RAW_HERO.is_file():
        print(f"Skipping hero wrap (not found: {RAW_HERO})")
        return
    raw = Image.open(RAW_HERO).convert("RGB")
    chrome = build_terminal_frame(raw.width, raw.height)
    framed = chrome.wrap(raw)
    framed.save(OUT_HERO, optimize=True)
    size_kb = OUT_HERO.stat().st_size / 1024
    print(f"Wrote {OUT_HERO} ({framed.width}x{framed.height}, {size_kb:.1f} KiB)")


def main() -> int:
    wrap_hero()

    frames, fps = load_frames(RAW_GIF)
    hits = detect_events(frames)
    print(f"Loaded {len(frames)} frames at {fps:.2f} fps; detected {len(hits)}/22 key transitions:")
    for f, label in hits:
        print(f"  f={f:3d} ({f / fps:5.2f}s): {label}")

    chrome = build_terminal_frame(frames[0].width, frames[0].height)
    with tempfile.TemporaryDirectory(prefix="sessiontower-demo-") as td:
        tmp_dir = Path(td)
        composite_frames(frames, hits, chrome, tmp_dir)
        encode_gif(tmp_dir, OUT_GIF, fps)

    size_mb = OUT_GIF.stat().st_size / (1024 * 1024)
    out_im = Image.open(OUT_GIF)
    print(f"Wrote {OUT_GIF} ({out_im.width}x{out_im.height}, {size_mb:.2f} MiB)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
