#!/usr/bin/env python3
"""Draws the wallpaper of Plumora, the wings of a phoenix, in the light and the dark look: make-wallpaper.py <plumora>

It writes assets/wallpaper, and the small desks that the settings show. The colors of the sky are those of the day in
crates/plumora/src/shell/sky.rs. There are no filters: a shadow is some wide, faint lines, which are drawn much faster.
"""
import math
import pathlib
import re
import sys

WIDTH, HEIGHT = 1366, 768
LOOKS = {
    "light": {
        "sky": ("#cfdcfb", "#e9e2fa", "#f7e4ec"),
        "feathers": ("#ffd28a", "#ff9f5e", "#f0688a", "#b45ad0", "#7a5ce0", "#5a49c4", "#40349a"),
        "glow": (("#ff9d6a", 0.5), ("#f08ac0", 0.45)),
        "shadow": ("#2a1a5e", 0.03), "half": 0.15, "barbs": 0.17, "shaft": 0.55,
    },
    "dark": {
        "sky": ("#1b1a3a", "#2b2352", "#4a2f63"),
        "feathers": ("#ffb863", "#f0743f", "#c43f70", "#7d37a6", "#4c35a4", "#33287c", "#221c58"),
        "glow": (("#ff6a3d", 0.3), ("#c04a90", 0.28)),
        "shadow": ("#06041a", 0.055), "half": 0.08, "barbs": 0.10, "shaft": 0.35,
    },
}
# Rows from the far one to the near one: how many feathers, how long and wide, from which angle to which, and their colors.
RIGHT = [(12, 1010, 130, 196, 268, 1.0, 0.70), (11, 820, 116, 192, 268, 0.86, 0.50), (10, 630, 102, 188, 268, 0.64, 0.32),
         (9, 455, 88, 184, 268, 0.42, 0.14), (8, 300, 72, 182, 268, 0.22, 0.0)]
LEFT = [(9, 650, 112, -88, -7, 1.0, 0.70), (8, 515, 98, -88, -5, 0.86, 0.50), (7, 390, 84, -88, -4, 0.60, 0.28),
        (6, 265, 68, -88, -2, 0.34, 0.06)]
# Some that fell out: where, which way, how long and wide, and the color.
LOOSE = [(300, 178, -28, 170, 40, 0.42), (468, 84, 20, 100, 26, 0.12)]
# How far along a feather its outline has a point: more of them at the round tip.
ALONG = [step / 20 * 0.7 for step in range(20)] + [0.7 + 0.3 * math.sin(step / 18 * math.pi / 2) for step in range(19)]


def blend(colors, place):
    place = max(0, min(1, place)) * (len(colors) - 1)
    first = min(int(place), len(colors) - 2)
    parts = [[int(color[at:at + 2], 16) for at in (1, 3, 5)] for color in colors[first:first + 2]]
    return "#" + "".join(f"{round(a + (b - a) * (place - first)):02x}" for a, b in zip(*parts))


def points(places, exact=1):
    return " ".join(f"{x:.{exact}f},{y:.{exact}f}" for x, y in places)


class Drawing:
    def __init__(self, look, fine=True):
        self.look, self.fine, self.colors, self.shapes = LOOKS[look], fine, [], []

    def feather(self, corner, angle, length, width, colors, side=1, bend=0.30):
        look, (across, down) = self.look, (math.cos(angle), math.sin(angle))

        def at(along, off):
            x, y = along * length, side * (off + bend * length * (along * along - 0.25 * along))
            return corner[0] + x * across - y * down, corner[1] + x * down + y * across

        def half(along, which):
            grown = math.sin(min(1, along * 1.02) ** 1.5 * math.pi / 2) if along < 0.8 else 1
            tip = 1 if along < 0.7 else max(0, 1 - ((along - 0.7) / 0.3) ** 2.2) ** 0.62
            return which * width * (0.5 if which > 0 else 0.36) * grown * tip

        upper, lower = ([at(along, half(along, which)) for along in ALONG] for which in (-1, 1))
        middle, number = [at(along, 0) for along in ALONG], len(self.colors)
        (x1, y1), (x2, y2) = at(0.2, 0), at(1, 0)
        stops = "".join(f'<stop offset="{place}" stop-color="{color}"/>' for place, color in zip((0, 0.65, 1), colors))
        self.colors.append(f'<linearGradient id="f{number}" gradientUnits="userSpaceOnUse" x1="{x1:.0f}" y1="{y1:.0f}" '
                           f'x2="{x2:.0f}" y2="{y2:.0f}">{stops}</linearGradient>')
        exact = 1 if self.fine else 0
        outline = points((upper + lower[::-1])[::1 if self.fine else 3], exact)
        if self.fine:
            ink, faint = look["shadow"]
            wide = "".join(f'<use href="#o{number}" stroke-width="{2 + 34 * (step / 9) ** 1.4:.0f}"/>' for step in range(10))
            self.colors.append(f'<polygon id="o{number}" points="{outline}"/>')
            self.shapes.append(f'<g transform="translate(-3 5)" fill="none" stroke="{ink}" stroke-opacity="{faint}" stroke-linejoin="round">{wide}</g>')
            self.shapes.append(f'<use href="#o{number}" fill="url(#f{number})"/>')
        else:
            self.shapes.append(f'<polygon fill="url(#f{number})" points="{outline}"/>')
        if self.fine:
            self.shapes.append(f'<polygon fill="#fff" opacity="{look["half"]}" points="{points(upper + middle[::-1])}"/>')
            barbs = ""
            for start in (0.30 + 0.026 * step for step in range(25)):
                for which in (-1, 1):
                    end = min(1, start + 0.075)
                    places = at(start, 0), at(start + 0.035, half(start + 0.03, which) * 0.6), at(end, half(end, which))
                    barbs += "M%.1f %.1fQ%.1f %.1f %.1f %.1f" % sum(places, ())
            self.shapes.append(f'<path fill="none" stroke="#fff" stroke-width=".7" opacity="{look["barbs"]}" d="{barbs}"/>')
        self.shapes.append(f'<polyline fill="none" stroke="#fff" stroke-width="1.6" stroke-linecap="round" '
                           f'opacity="{look["shaft"]}" points="{points(middle[:-1:3], exact)}"/>')

    def wing(self, corner, rows, side):
        colors = self.look["feathers"]
        for count, length, width, start, end, root, tip in rows:
            for part in (step / (count - 1) for step in range(count)):
                angle = math.radians(start + (end - start) * part)
                long = length * (1 - 0.1 * math.sin(part * math.pi) + 0.05 * math.cos(3 * part))
                own = root + 0.1 * (1 - part), tip + (root - tip) * 0.35 + 0.05 * part, tip - 0.1
                self.feather(corner, angle, long, width, [blend(colors, place) for place in own], side)

    def inside(self):
        """What the drawing has without the element around it."""
        self.wing((WIDTH + 40, HEIGHT + 70), RIGHT, 1)
        self.wing((-46, HEIGHT + 64), LEFT, -1)
        for x, y, angle, length, width, place in LOOSE:
            colors = [blend(self.look["feathers"], place + more) for more in (0.2, 0, -0.15)]
            self.feather((x, y), math.radians(angle), length, width, colors, 1, 0.35)
        first, second, third = self.look["sky"]
        sky = (f'<linearGradient id="s" x1="0" y1="0" x2=".7" y2="1"><stop stop-color="{first}"/><stop offset=".55" '
               f'stop-color="{second}"/><stop offset="1" stop-color="{third}"/></linearGradient>')
        glow = "".join(f'<radialGradient id="g{place}" cx="{place}" cy="1" r=".8"><stop stop-color="{color}" stop-opacity="{strong}"/>'
                       f'<stop offset="1" stop-color="{color}" stop-opacity="0"/></radialGradient>'
                       for place, (color, strong) in zip((1, 0), self.look["glow"]))
        ground = "".join(f'<path fill="url(#{name})" d="M0 0h{WIDTH}v{HEIGHT}H0z"/>' for name in ("s", "g1", "g0"))
        return f'<defs>{sky}{glow}{"".join(self.colors)}</defs>{ground}{"".join(self.shapes)}'


def main():
    root = pathlib.Path(sys.argv[1])
    for look in LOOKS:
        whole = (f'<svg xmlns="http://www.w3.org/2000/svg" width="2560" height="1440" viewBox="0 0 {WIDTH} {HEIGHT}" '
                 f'preserveAspectRatio="none">{Drawing(look).inside()}</svg>')
        (root / f"assets/wallpaper/plumora-{look}.svg").write_text(whole, newline="\n")
        # The small desk keeps its windows and its bar, which begin with the first icon.
        desk = root / f"assets/logo/desk-{look}.svg"
        before, _, rest = re.match(r'(.*?<g clip-path="url\(#corners\)">)(.*?)(<rect x="38\.4187" y="38\.4187".*)', desk.read_text(), re.S).groups()
        desk.write_text(before + Drawing(look, fine=False).inside() + rest, newline="\n")


if __name__ == "__main__":
    main()
