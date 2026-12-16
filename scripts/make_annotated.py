#!/usr/bin/env python3
"""Annotated illustration: what each diameter and height of a cap/adapter is.

Builds a GL45 cap with a GL32 neck through the real entry, takes the axial
section screenshot (via scripts/make_images.py), measures the section's pixel
extents to get the true scale, then draws numbered dimension lines at the
values the plugin solved. Needs Pillow: `pip install pillow`.
Usage: python3 scripts/make_annotated.py   (SOLIDCRAFT_CLI as for make_images)
"""
import os
import sys
import tempfile

from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import make_images as mi  # noqa: E402

OUT = os.path.join(mi.IMAGES, "adapter-GL45-GL32-annotated.png")
BLUE, ORANGE, GREY = (25, 80, 190), (205, 105, 10), (60, 60, 60)
FONTS = ["/System/Library/Fonts/Supplemental/Arial.ttf", "/System/Library/Fonts/Helvetica.ttc",
         "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"]


def font(size):
    for path in FONTS:
        if os.path.exists(path):
            return ImageFont.truetype(path, size)
    return ImageFont.load_default(size)


def build_raw(path, entry_params):
    with tempfile.TemporaryDirectory() as tmp:
        session = mi.Session(tmp)
        session.run("file.new")
        dims = session.entry("build-lid", entry_params)["dimensions"]
        session.run("browser.visibility", visible=False, folder="sketches")
        session.run("browser.visibility", visible=False, folder="construction")
        mi.section_on_axis(session)
        session.screenshot(path, axes=False, grid=False, view="front", width=1920, height=1200)
        session.close()
    return dims


def section_extents(image):
    """Pixel box of the green section hatching: cap outer diameter x total height."""
    px = image.load()
    xs, ys = [], []
    for y in range(0, image.height, 2):
        for x in range(0, image.width, 2):
            r, g, b = px[x, y]
            if g > r + 12 and g > b + 4 and g > 150:
                xs.append(x)
                ys.append(y)
    return min(xs), max(xs), min(ys), max(ys)


class Canvas:
    def __init__(self, image, cx, base, scale):
        self.im, self.d, self.cx, self.base, self.s = image, ImageDraw.Draw(image), cx, base, scale
        self.f, self.fs = font(26), font(21)

    def x(self, r):
        return self.cx + r * self.s

    def y(self, z):
        return self.base - z * self.s

    def arrow(self, a, b, color):
        self.d.line([a, b], fill=color, width=2)
        for tip, tail in ((a, b), (b, a)):
            dx, dy = tail[0] - tip[0], tail[1] - tip[1]
            n = (dx * dx + dy * dy) ** 0.5 or 1
            ux, uy = dx / n, dy / n
            p1 = (tip[0] + 13 * ux - 5 * uy, tip[1] + 13 * uy + 5 * ux)
            p2 = (tip[0] + 13 * ux + 5 * uy, tip[1] + 13 * uy - 5 * ux)
            self.d.polygon([tip, p1, p2], fill=color)

    def bubble(self, xy, text, color):
        r = 17
        self.d.ellipse([xy[0] - r, xy[1] - r, xy[0] + r, xy[1] + r], fill="white", outline=color, width=3)
        self.d.text(xy, text, fill=color, font=self.fs, anchor="mm")

    def diameter(self, r, z_from, y_line, label, color, above=False):
        """Diameter 2r: extension lines from z_from to y_line, arrows between."""
        xl, xr = self.x(-r), self.x(r)
        y0 = self.y(z_from)
        for x in (xl, xr):
            self.d.line([(x, y0), (x, y_line + (-8 if above else 8))], fill=color, width=1)
        self.arrow((xl, y_line), (xr, y_line), color)
        self.bubble((self.cx, y_line), label, color)

    def height(self, z0, z1, x_line, x_from, label, color):
        for z in (z0, z1):
            self.d.line([(x_from, self.y(z)), (x_line + 8, self.y(z))], fill=color, width=1)
        self.arrow((x_line, self.y(z0)), (x_line, self.y(z1)), color)
        self.bubble((x_line, (self.y(z0) + self.y(z1)) / 2), label, color)


def main():
    raw = os.path.join(tempfile.gettempdir(), "din168-annotated-raw.png")
    dims = build_raw(raw, {"inner_id": "GL45", "outer_id": "GL32"})
    image = Image.open(raw).convert("RGB")
    x0, x1, y0, y1 = section_extents(image)
    scale = (x1 - x0) / (2 * dims["cap_outer_r"])
    cx, base = (x0 + x1) / 2, y1 + 1
    top = base - dims["lid_height"] * scale
    print("scale %.2f px/mm; section %d..%d x %d..%d" % (scale, x0, x1, y0, y1), "height px", round(base - top))

    c = Canvas(image, cx, base, scale)
    z_skirt, z_plate = dims["skirt_height"], dims["skirt_height"] + dims["plate_thickness"]
    z_top = dims["lid_height"]
    # Cap side (internal thread, GL45): below the open end.
    c.diameter(dims["inner_bore_r"], 0, base + 40, "3", BLUE)
    c.diameter(dims["inner_groove_root_r"], 0, base + 80, "2", BLUE)
    c.diameter(dims["cap_outer_r"], 0, base + 120, "1", GREY)
    # Neck side (external thread, GL32): above the neck.
    c.diameter(dims["through_bore_r"], z_top, top - 40, "6", GREY, above=True)
    c.diameter(dims["outer_core_r"], z_top, top - 80, "5", ORANGE, above=True)
    c.diameter(dims["outer_crest_r"], z_top, top - 120, "4", ORANGE, above=True)
    # Heights on the right.
    xr = c.x(dims["cap_outer_r"])
    c.height(0, z_skirt, xr + 60, xr, "A", BLUE)
    c.height(z_skirt, z_plate, xr + 60, xr, "B", GREY)
    c.height(z_plate, z_top, xr + 60, c.x(dims["outer_crest_r"]), "C", ORANGE)
    c.height(0, z_top, xr + 120, xr, "H", GREY)

    crop = image.crop((int(cx - 560), int(top - 190), int(cx + 560), int(base + 160)))
    rows = [
        ("1", GREY, "Cap outer diameter", dims["cap_outer_r"] * 2, "the cap barrel: groove root + 2 x cap_wall"),
        ("2", BLUE, "Internal major diameter", dims["inner_groove_root_r"] * 2, "GL45 groove root; the glass neck's crest rides here"),
        ("3", BLUE, "Internal minor diameter", dims["inner_bore_r"] * 2, "GL45 bore (thread core) incl. inner_clearance"),
        ("4", ORANGE, "Neck crest diameter", dims["outer_crest_r"] * 2, "GL32 male thread outside, what a GL32 cap grips"),
        ("5", ORANGE, "Neck core diameter", dims["outer_core_r"] * 2, "GL32 male thread root (bead sits on this)"),
        ("6", GREY, "Through bore", dims["through_bore_r"] * 2, "opening through the plate and the neck"),
        ("A", BLUE, "Skirt height", dims["skirt_height"], "internal-thread engagement (GL45 cap side)"),
        ("B", GREY, "Plate thickness", dims["plate_thickness"], "closes the cap between skirt and neck"),
        ("C", ORANGE, "Neck riser height", dims["riser_height"], "GL32 neck, %s bead turns" % dims["outer_bead_turns"]),
        ("H", GREY, "Overall height", dims["lid_height"], ""),
    ]
    row_h, pad = 40, 18
    header = 92
    canvas = Image.new("RGB", (crop.width, crop.height + header + row_h * len(rows) + pad * 2), "white")
    canvas.paste(crop, (0, header))
    d = ImageDraw.Draw(canvas)
    d.text((24, 20), "Adapter GL45 cap  ->  GL32 neck  (section on the axis, mm)", fill=(20, 20, 20), font=font(30))
    d.text((24, 62), "blue = cap side (internal thread)    orange = neck side (external thread)    grey = body",
           fill=(70, 70, 70), font=font(20))
    y = header + crop.height + pad
    label_font, note_font = font(23), font(20)
    for key, color, name, value, note in rows:
        d.ellipse([24, y + 4, 24 + 32, y + 36], outline=color, width=3, fill="white")
        d.text((40, y + 20), key, fill=color, font=font(20), anchor="mm")
        d.text((76, y + 20), "%s  %.2f mm" % (name, value), fill=(20, 20, 20), font=label_font, anchor="lm")
        d.text((560, y + 20), note, fill=(80, 80, 80), font=note_font, anchor="lm")
        y += row_h
    canvas.save(OUT)
    print("%s: %dx%d" % (OUT, canvas.width, canvas.height))


if __name__ == "__main__":
    main()
