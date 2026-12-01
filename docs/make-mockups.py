#!/usr/bin/env python3
"""Draws the README mockups of the Wi-Fi Watch popup, using made-up example data.

Usage (from the repo root):  python3 docs/make-mockups.py [output-dir]   (default: docs)
Writes popup-alert.svg and popup-watch-mode.svg. The layout follows popup_view()
in src/main.rs; update it here if the popup changes.
"""
import os
import sys
from html import escape

ACCENT = "#63d0df"
RED = "#d01b1b"
DESTRUCT = "#e5534b"
FG = "#e6e6e6"
DIM = "#9a9a9a"
FONT = "'Fira Sans','Open Sans','Segoe UI',sans-serif"


class Svg:
    def __init__(self):
        self.out = []

    def add(self, s):
        self.out.append(s)

    def text(self, x, y, s, size=14, fill=FG, weight="normal", anchor="start"):
        self.add(f'<text x="{x}" y="{y}" font-size="{size}" fill="{fill}" font-weight="{weight}" '
                 f'text-anchor="{anchor}">{escape(s)}</text>')

    def rect(self, x, y, w, h, fill, rx=0, stroke=None, extra=""):
        st = f' stroke="{stroke}"' if stroke else ""
        self.add(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{fill}"{st}{extra}/>')

    # widgets ----------------------------------------------------------
    def radio(self, x, y, label, on, size=14):
        cy = y - 5
        if on:
            self.add(f'<circle cx="{x+8}" cy="{cy}" r="8" fill="{ACCENT}"/>')
            self.add(f'<circle cx="{x+8}" cy="{cy}" r="3.5" fill="#1b1b1b"/>')
        else:
            self.add(f'<circle cx="{x+8}" cy="{cy}" r="7.5" fill="none" stroke="#7a7a7a" stroke-width="1.5"/>')
        self.text(x + 24, y, label, size)

    def caption(self, x, y, s):
        self.text(x, y, s, 12, DIM)

    def input(self, x, y, w, value, placeholder=False):
        self.rect(x, y, w, 32, "#262626", 8, "#3d3d3d")
        self.text(x + 12, y + 21, value, 14, "#777" if placeholder else FG)

    def toggler(self, xr, cy, on):
        x = xr - 40
        self.rect(x, cy - 11, 40, 22, ACCENT if on else "#4a4a4a", 11)
        kx = x + 29 if on else x + 11
        self.add(f'<circle cx="{kx}" cy="{cy}" r="8" fill="{"#1b1b1b" if on else "#d0d0d0"}"/>')

    def item(self, x, y, w, label, on):
        self.text(x, y + 5, label)
        self.toggler(x + w, y, on)

    def text_button(self, x, y, label, enabled=True):
        self.text(x, y, label, 14, ACCENT if enabled else "#666", "bold")
        return x + len(label) * 8 + 20

    def button(self, x, y, label, kind="suggested", enabled=True, w=None):
        w = w or len(label) * 8 + 28
        fill = {"suggested": ACCENT, "standard": "#3a3a3a", "destructive": DESTRUCT}[kind]
        txt = "#111" if kind == "suggested" else "#fff"
        op = "" if enabled else ' opacity="0.4"'
        self.add(f'<g{op}>')
        self.rect(x, y, w, 32, fill, 16)
        self.text(x + w / 2, y + 21, label, 14, txt, "bold", "middle")
        self.add('</g>')
        return w

    def divider(self, x, y, w):
        self.rect(x, y, w, 1, "#3a3a3a")


def popup(s, d):
    W = 820
    PX, PY, PW = 20, 52, 780  # popup position/size
    L, R, CW = PX + 20, PX + 20 + 358 + 24, 358

    # panel bar with the applet label
    s.rect(0, 0, W, 38, "#262626")
    s.text(16, 24, "Workspaces    Applications", 14, "#cfcfcf")
    lx = 470
    if d["alert"]:
        s.rect(lx - 10, 6, d["label_w"], 26, RED, 6)
    else:
        s.rect(lx - 10, 6, d["label_w"], 26, "#3a3a3a", 6)
    s.text(lx, 24, d["label"], 14, "#fff")
    for i in range(4):
        s.add(f'<circle cx="{700 + i*25}" cy="19" r="5" fill="#cfcfcf"/>')

    # popup body
    s.rect(PX, PY, PW, d["height"], "#1b1b1b", 14, "#333")
    y = PY + 36
    s.text(L, y, "Wi-Fi Watch", 20, FG, "bold")
    st_fill = "#ff8a80" if d["alert"] else FG
    s.text(L + 136, y - 2, d["status"], 13, st_fill)
    y += 16
    s.divider(L, y, 740)

    # left column
    ly = y + 30
    s.text(L, ly, "Flash red when…", 15, FG, "bold")
    ly += 28
    s.radio(L, ly, "on any network except trusted ones", d["trusted"])
    ly += 26
    s.radio(L, ly, "on a watched network (list the bad ones)", not d["trusted"])
    for cap, val, ph in d["fields"]:
        ly += 26
        s.caption(L, ly, cap)
        ly += 8
        s.input(L, ly, CW, val, ph)
        ly += 32
    ly += 20
    s.caption(L, ly, "Ranges: 10.0.0.0/24 or starts-with 192.168.50.")
    if d["trusted"]:
        ly += 26
        s.caption(L, ly, "Trusted router / access-point MACs (empty = ignore)")
        ly += 8
        s.input(L, ly, CW, d["macs"][0], d["macs"][1])
        ly += 52
        s.caption(L, ly, d["hw_now"])
    ly += 30
    bx = L
    for lbl, en in d["add_buttons"]:
        bx = s.text_button(bx, ly, lbl, en)
    if d["trusted"]:
        ly += 32
        s.item(L, ly, CW, "All filled-in checks must match (off = any one)", d["require_all"])

    # right column
    ry = y + 30
    s.text(R, ry, "Display & behaviour", 15, FG, "bold")
    ry += 28
    s.item(R, ry - 5, CW, "Ignore upper/lower case", True)
    ry += 34
    s.item(R, ry - 5, CW, "Blink (off = solid red)", True)
    ry += 34
    s.text(R, ry, "Safety re-check (seconds)")
    s.input(R + CW - 80, ry - 21, 80, "60")
    ry += 34
    s.caption(R, ry, "Panel text — {ssid} {ip} {iface}")
    ry += 8
    s.input(R, ry, CW, "{ssid}  {ip}")
    ry += 58
    s.item(R, ry - 5, CW, "Keep a history log", d["history"])
    ry += 34
    s.item(R, ry - 5, CW, "Start automatically at login", True)
    ry += 34
    s.caption(R, ry, "Switch to a saved Wi-Fi network")
    ry += 22
    list_top = ry
    for i, (lbl, sel) in enumerate(d["saved"]):
        s.radio(R, ry + 12, lbl, sel)
        ry += 30
    cw = s.button(0, -100, d["connect"], enabled=d["connect_on"])  # measure only
    s.out.pop(); s.out.pop(); s.out.pop(); s.out.pop()
    s.button(R + CW - cw, ry - 30 - 8 + 4, d["connect"], enabled=d["connect_on"])

    # bottom bar
    by = PY + d["height"] - 60
    s.divider(L, by, 740)
    by += 12
    x = L
    x += s.button(x, by, "Exit Wi-Fi Watch", "destructive") + 14
    x = s.text_button(x, by + 21, "Config file")
    s.text_button(x, by + 21, "History")
    if d["notice"]:
        s.text(PX + PW / 2 + 70, by + 21, d["notice"], 14, FG, "normal", "middle")
    sw = s.button(0, -100, "Save"); [s.out.pop() for _ in range(4)]
    rw = s.button(0, -100, "Revert", "standard"); [s.out.pop() for _ in range(4)]
    s.button(PX + PW - 20 - sw, by, "Save", enabled=d["dirty"])
    s.button(PX + PW - 20 - sw - 8 - rw, by, "Revert", "standard", enabled=d["dirty"])


def render(d, title):
    s = Svg()
    popup(s, d)
    H = 52 + d["height"] + 20
    head = (f'<svg xmlns="http://www.w3.org/2000/svg" width="820" height="{H}" viewBox="0 0 820 {H}" '
            f'font-family="{FONT}" xml:space="preserve">\n  <title>{escape(title)}</title>\n'
            f'  <rect width="820" height="{H}" rx="12" fill="#101010"/>\n')
    return head + "\n".join("  " + x for x in s.out) + "\n</svg>\n"


ALERT = dict(
    alert=True, label="CoffeeShop  10.0.0.37", label_w=190, height=600, trusted=True,
    status="CoffeeShop  ·  10.0.0.37   —   ⚠ ALERT: name not trusted, IP not in trusted ranges",
    fields=[("Trusted network names (comma-separated; empty = ignore)", "HomeWiFi, OfficeWiFi", False),
            ("Trusted IP ranges (empty = ignore)", "192.168.1.0/24", False)],
    macs=("aa:bb:cc:dd:ee:ff", True),
    hw_now="Now: router 10.0.0.1 3c:22:fb:10:7a:01  ·  AP 3c:22:fb:10:7a:02",
    add_buttons=[("+ Network", True), ("+ IP range", True), ("+ Router", True)],
    require_all=False, history=True,
    saved=[("CoffeeShop — connected", False), ("HomeWiFi — in range", True),
           ("OfficeWiFi", False), ("Phone hotspot", False)],
    connect="Connect", connect_on=True, notice="", dirty=False,
)

WATCH = dict(
    alert=False, label="HomeWiFi  192.168.1.42", label_w=196, height=600, trusted=False,
    status="HomeWiFi  ·  192.168.1.42   —   OK: not a watched network",
    fields=[("Watched network names (comma-separated)", "CoffeeShop, GuestNet", False),
            ("Watched IP ranges", "10.0.0.0/24", False)],
    add_buttons=[("+ Network", True), ("+ IP range", True)],
    history=True,
    saved=[("HomeWiFi — connected", True), ("OfficeWiFi — in range", False),
           ("CoffeeShop", False), ("Phone hotspot", False)],
    connect="Connect", connect_on=False, notice="Connected to HomeWiFi.", dirty=False,
)

if __name__ == "__main__":
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.abspath(__file__))
    open(f"{out}/popup-alert.svg", "w").write(render(
        ALERT, "Wi-Fi Watch popup on an untrusted network: red panel label, alert status, and the saved-network switcher with HomeWiFi selected"))
    open(f"{out}/popup-watch-mode.svg", "w").write(render(
        WATCH, "Wi-Fi Watch popup in watch mode after switching back to HomeWiFi"))
