#!/usr/bin/env python3
"""Draws the README mockups of the Wi-Fi Watch popup, using made-up example data.

Usage (from the repo root):  python3 docs/make-mockups.py [output-dir]   (default: docs)
Writes, for the new layout: popup-alert.svg, popup-watch-mode.svg, popup-watch-alert.svg,
popup-quiet.svg and popup-switching.svg (status_page()); popup-settings.svg,
popup-settings-alert.svg, popup-settings-label.svg and popup-settings-general.svg
(settings_page() with rules_settings(), alert_settings(), label_settings() and
general_settings()); popup-setup.svg (setup_page()); panel-styles.svg (view(), the panel
label); and popup-classic.svg for the classic layout (classic_popup_view()).
The layouts follow those functions in src/main.rs; update them here if the popup changes.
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


def classic_popup(s, d):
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


def render_classic(d, title):
    s = Svg()
    classic_popup(s, d)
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

# ---------------------------------------------------------------------------
# New layout (ui = "new")
# ---------------------------------------------------------------------------

GREEN = "#3fb96f"
AMBER = "#e09b2d"
CARD = "#262626"
HOVER = "#333333"  # an applet-menu row under the mouse
SHIELD = "M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z"


def blend(color, alpha, bg="#1b1b1b"):
    """`color` at `alpha` over `bg`, as a solid colour (some SVG renderers ignore opacity)."""
    c = [int(color[i:i + 2], 16) for i in (1, 3, 5)]
    b = [int(bg[i:i + 2], 16) for i in (1, 3, 5)]
    return "#" + "".join(f"{round(x * alpha + y * (1 - alpha)):02x}" for x, y in zip(c, b))


def tw(label, size=14):
    """Rough text width in px."""
    return len(label) * size * 0.52


def shield(s, x, y, size, color, ok):
    k = size / 24
    mark = "M8.5 12l2.5 2.5 4.5-5" if ok else "M12 8v5M12 16.5v.5"
    s.add(f'<g transform="translate({x},{y}) scale({k})" fill="none" stroke="{color}" stroke-width="2" '
          f'stroke-linecap="round" stroke-linejoin="round"><path d="{SHIELD}"/><path d="{mark}"/></g>')


def signal(s, x, y, bars):
    """Wi-Fi icon, 18 px, top-left at x,y; bars = 0..3 lit arcs."""
    k = 18 / 24
    arcs = ["M2 8.5a15 15 0 0 1 20 0", "M5 12a10 10 0 0 1 14 0", "M8.5 15.5a5 5 0 0 1 7 0"]
    parts = "".join(f'<path d="{a}" stroke="{FG if 3 - i <= bars else "#555"}"/>' for i, a in enumerate(arcs))
    s.add(f'<g transform="translate({x},{y}) scale({k})" fill="none" stroke-width="2" '
          f'stroke-linecap="round">{parts}<circle cx="12" cy="19" r="1" fill="{FG}"/></g>')


def pill(s, x, y, label, color, bg):
    w = tw(label, 12) + 18
    s.add(f'<rect x="{x}" y="{y}" width="{w}" height="20" rx="10" fill="{blend(color, 0.28, bg)}"/>')
    s.text(x + 9, y + 14, label, 12)
    return x + w + 6


def panel(s, W, label, alert, lx, y0=0):
    """The top panel with the applet label at lx. alert: False (grey, as while its popup is
    open), None (no box), True (red), "quiet" (amber) or a (background, text) pair of colours."""
    s.rect(0, y0, W, 38, "#262626")
    s.text(16, y0 + 24, "Workspaces    Applications", 14, "#cfcfcf")
    if alert is None or alert is False:
        bg, fg = (None if alert is None else "#3a3a3a"), "#fff"
    elif alert is True:
        bg, fg = RED, "#fff"
    elif alert == "quiet":
        bg, fg = AMBER, "#1b1b1b"
    else:
        bg, fg = alert
    if bg:
        s.rect(lx - 10, y0 + 6, tw(label) + 22, 26, bg, 6)
    s.text(lx, y0 + 24, label, 14, fg)
    for i in range(3):
        s.add(f'<circle cx="{W - 90 + i * 25}" cy="{y0 + 19}" r="5" fill="#cfcfcf"/>')


def popup_frame(s, x, y, w):
    """Reserve the popup background; call the returned function with the final height."""
    i = len(s.out)
    s.out.append("")
    def close(h):
        s.out[i] = f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="14" fill="#1b1b1b" stroke="#333"/>'
    return close


def text_button_right(s, xr, y, label):
    s.text(xr, y, label, 14, ACCENT, "bold", "end")


def status_popup(s, d, px, py):
    """Follows App::status_page()."""
    W = 400
    close = popup_frame(s, px, py, W)
    L, R = px + 16, px + W - 16
    CW = R - L
    y = py + 14

    # status card
    quiet = d.get("quiet")
    color = AMBER if quiet else RED if d["alert"] else GREEN
    card_h = 14 + 32 + 10 + 20 + 10 + 14 + 14 + (24 if quiet else 0)
    card_bg = blend(color, 0.16)
    s.add(f'<rect x="{L}" y="{y}" width="{CW}" height="{card_h}" rx="10" fill="{card_bg}" '
          f'stroke="{blend(color, 0.55)}"/>')
    shield(s, L + 14, y + 14, 32, blend(color, 0.8, "#ffffff"), not d["alert"])
    s.text(L + 58, y + 28, d["title"], 14, FG, "bold")
    s.text(L + 58, y + 44, d["where"], 12, DIM)
    x = L + 14
    for label, ok in d["pills"]:
        x = pill(s, x, y + 56, label, GREEN if ok else RED, card_bg)
    s.text(L + 14, y + 100, d["router"], 12, DIM)
    if quiet:
        s.text(L + 14, y + 124, f"Alert quieted until {quiet} or until the network changes", 12, DIM)
    y += card_h + 12

    # fixes, offered only while the alert is on
    busy = d.get("connecting")
    if quiet:
        s.button(L, y, "Alert again now", "standard", w=CW)
        y += 32 + 12
    elif d["alert"]:
        if d.get("switch"):
            s.button(L, y, d["switch"], w=CW, enabled=not busy)
            y += 32 + 8
        if d.get("trust", True):
            half = (CW - 8) / 2
            s.button(L, y, "Trust this network", "standard", w=half)
            s.button(L + half + 8, y, "Quiet for 1 hour", "standard", w=half)
        else:
            s.button(L, y, "Quiet for 1 hour", "standard", w=CW)
        y += 32 + 12

    s.divider(L, y, CW)
    y += 22
    s.caption(L, y, "Saved networks")
    y += 8
    # Rows other than the connected one are buttons that connect when clicked;
    # d["hover"] names the one drawn as if under the mouse.
    # d["connecting"] names the network being joined: its status reads "Connecting…"
    # and every other row and button is disabled until it finishes.
    for name, status, bars, action, active in d["saved"]:
        if name == d.get("hover"):
            s.rect(L, y, CW, 48, HOVER)
        dim = busy and name != busy
        if dim:
            s.add('<g opacity="0.45">')
        signal(s, L + 8, y + 15, bars)
        s.text(L + 40, y + 21, name, 14)
        s.text(L + 40, y + 38, "Connecting…" if name == busy else status, 12, DIM)
        if action:
            text_button_right(s, R - 10, y + 29, action)
        if dim:
            s.add('</g>')
        y += 50
    if d["notice"]:
        y += 12
        s.text(L, y + 4, d["notice"], 14)
        y += 12
    y += 10
    s.divider(L, y, CW)
    y += 30
    x = s.text_button(L + 4, y, "Settings…")
    s.text_button(x, y, "History")
    text_button_right(s, R - 4, y, "Quit")
    close(y + 18 - py)
    return y + 18


def render_status(d, title):
    W = 560
    s = Svg()
    panel(s, W, d["label"], "quiet" if d.get("quiet") else d["alert"], 250)
    end = status_popup(s, d, 140, 50)
    return wrap(s, W, end + 20, title)


def setup_popup(s, px, py):
    """Follows App::setup_page()."""
    W = 400
    close = popup_frame(s, px, py, W)
    L = px + 16
    CW = W - 32
    y = py + 36
    s.text(L, y, "Set up Wi-Fi Watch", 20, FG, "bold")
    y += 30
    s.text(L, y, "You're on HomeWiFi (192.168.1.42). How should")
    s.text(L, y + 20, "Wi-Fi Watch treat it?")
    y += 36
    for title, sub, kind in [("Trust it, alert everywhere else", "Saves its name, IP range and router", "suggested"),
                             ("Alert while I'm on it", "For a lab or test network", "standard")]:
        s.rect(L, y, CW, 56, ACCENT if kind == "suggested" else "#3a3a3a", 16)
        fg, sub_fg = ("#111", "#1d3a3e") if kind == "suggested" else ("#fff", "#bdbdbd")
        s.text(L + 14, y + 24, title, 14, fg, "bold")
        s.text(L + 14, y + 42, sub, 12, sub_fg)
        y += 56 + 12
    y += 10
    s.text_button(L, y, "Just show the network name for now")
    y += 26
    s.caption(L, y, "You can change this later in Settings.")
    close(y + 18 - py)
    return y + 18


def render_setup(title):
    W = 560
    s = Svg()
    panel(s, W, "HomeWiFi  192.168.1.42", False, 250)
    end = setup_popup(s, 140, 50)
    return wrap(s, W, end + 20, title)


NAV_ICONS = {
    "Rules": f'<path d="{SHIELD}"/>',
    "Alert": '<path d="M12 4l9 16H3z"/><path d="M12 10v4M12 17v.5"/>',
    "Panel label": '<rect x="3" y="8" width="18" height="8" rx="2"/>',
    "History": '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
    "General": '<path d="M4 7h10M18 7h2M4 17h4M12 17h8"/><circle cx="16" cy="7" r="2"/><circle cx="10" cy="17" r="2"/>',
}


def nav_icon(s, x, y, name, color):
    k = 16 / 24
    s.add(f'<g transform="translate({x},{y}) scale({k})" fill="none" stroke="{color}" stroke-width="2" '
          f'stroke-linecap="round" stroke-linejoin="round">{NAV_ICONS[name]}</g>')


def chip(s, x, y, label):
    w = tw(label) + 40
    s.rect(x, y, w, 28, "#333", 8)
    s.text(x + 10, y + 19, label)
    s.text(x + w - 16, y + 19, "×", 15, DIM, "normal", "middle")
    return x + w + 6


def section(s, L, y, CW, title, rows):
    """A titled settings section: rows = list of (height, draw(y_top))."""
    if title:
        s.text(L, y + 14, title, 14, FG, "bold")
        y += 24
    h = sum(r[0] for r in rows)
    s.rect(L, y, CW, h, CARD, 10)
    for i, (rh, draw) in enumerate(rows):
        if i:
            s.divider(L + 12, y, CW - 24)
        draw(y)
        y += rh
    return y + 14


def settings_frame(s, px, py, page):
    """Follows App::settings_page(): header, navigation with `page` selected, and its title.
    Returns (X, CW, y, close) for drawing the page itself."""
    W = 720
    close = popup_frame(s, px, py, W)
    L = px + 16
    y = py + 14
    # header
    s.add(f'<path d="M{L + 18} {y + 9}l-7 7 7 7" fill="none" stroke="{FG}" stroke-width="2" '
          f'stroke-linecap="round" stroke-linejoin="round"/>')
    s.text(L + 40, y + 21, "Wi-Fi Watch settings", 14, FG, "bold")
    y += 44

    # navigation
    for i, name in enumerate(NAV_ICONS):
        ny = y + i * 38
        sel = name == page
        if sel:
            s.rect(L, ny, 170, 36, blend(ACCENT, 0.18), 8)
        nav_icon(s, L + 12, ny + 10, name, ACCENT if sel else FG)
        s.text(L + 38, ny + 23, name, 14, ACCENT if sel else FG)
    X = L + 190
    CW = px + W - 16 - X
    s.text(X, y + 20, page, 20, FG, "bold")
    # the navigation is 5 rows tall; short pages still end below it
    return X, CW, y + 44, lambda end: close(max(end, y + 5 * 38 + 14) - py)


def item_row(s, X, CW, label, control):
    """A settings::item: label on the left, `control(right_x, centre_y)` on the right."""
    def draw(top):
        s.text(X + 12, top + 27, label)
        control(X + CW - 12, top + 22)
    return (44, draw)


def settings_popup(s, px, py):
    """Follows rules_settings()."""
    X, CW, y, close = settings_frame(s, px, py, "Rules")
    s.caption(X, y, "Right now: HomeWiFi  —  ⚠ ALERT: router/AP not trusted")
    y += 24
    s.text(X, y, "Flash the panel label red when…")
    y += 12
    half = (CW - 10) / 2
    for i, (title, sub) in enumerate([("I'm not on a trusted network", "Best for laptops that travel"),
                                      ("I'm on a watched network", "Best for a test lab you might forget")]):
        x = X + i * (half + 10)
        s.rect(x, y, half, 56, ACCENT if i == 0 else "#3a3a3a", 16)
        s.text(x + 12, y + 24, title, 14, "#111" if i == 0 else "#fff", "bold")
        s.text(x + 12, y + 42, sub, 12, "#1d3a3e" if i == 0 else "#bdbdbd")
    y += 56 + 16

    def chips_row(values):
        def draw(top):
            x = X + 12
            for v in values:
                x = chip(s, x, top + 12, v)
        return (52, draw)

    def input_row(placeholder, current=None):
        def draw(top):
            iw = CW - 24 - 60 - (tw(current) + 24 if current else 0)
            s.input(X + 12, top + 12, iw, placeholder, True)
            s.button(X + 12 + iw + 8, top + 12, "Add", "standard", w=52)
            if current:
                s.text_button(X + 12 + iw + 72, top + 33, current)
        return (56, draw)

    y = section(s, X, y, CW, "Trusted network names",
                [chips_row(["HomeWiFi", "OfficeWiFi"]), input_row("HomeWiFi")])
    y = section(s, X, y, CW, "Trusted IP ranges",
                [chips_row(["192.168.1.0/24", "10.20.0.0/16"]), input_row("192.168.1.0/24 or 192.168.1.")])
    y = section(s, X, y, CW, "Trusted routers and access points",
                [chips_row(["02:00:5e:40:00:01"]), input_row("aa:bb:cc:dd:ee:ff", "+ This router")])

    def toggle_row(label):
        def draw(top):
            s.text(X + 12, top + 27, label)
            s.toggler(X + CW - 12, top + 22, True)
        return (44, draw)

    y = section(s, X, y, CW, "Matching", [toggle_row("Every filled-in list must match (off = any one)"),
                                          toggle_row("Ignore upper/lower case in names")])

    def tester_inputs(top):
        w = (CW - 32) / 2
        s.input(X + 12, top + 12, w, "CoffeeShop")
        s.input(X + 20 + w, top + 12, w, "10.0.0.37")

    def tester_result(top):
        s.text(X + 12, top + 24, "Would alert. name not trusted, IP not in trusted ranges,")
        s.text(X + 12, top + 44, "router/AP not trusted")

    y = section(s, X, y, CW, "Try a network", [(56, tester_inputs), (60, tester_result)])
    close(y)
    return y


def alert_page(s, px, py):
    """Follows alert_settings()."""
    X, CW, y, close = settings_frame(s, px, py, "Alert")

    def note(top):
        s.caption(X + 12, top + 22, "\"Quiet for 1 hour\" in the popup turns the alert amber and stops the blinking")
        s.caption(X + 12, top + 40, "until the hour is up or the network changes.")

    y = section(s, X, y, CW, None, [
        item_row(s, X, CW, "Blink (off = solid red)", lambda xr, cy: s.toggler(xr, cy, True)),
        item_row(s, X, CW, "Blink speed (milliseconds, 100-5000)",
                 lambda xr, cy: s.input(xr - 90, cy - 16, 90, "500")),
        (54, note),
    ])
    close(y)
    return y


def label_page(s, px, py, fmt, preview):
    """Follows label_settings(): the preset matching `fmt` is disabled."""
    X, CW, y, close = settings_frame(s, px, py, "Panel label")

    def editor(top):
        s.caption(X + 12, top + 22, "Text shown in the panel. Placeholders: {ssid} {ip} {iface}")
        s.input(X + 12, top + 32, CW - 24, fmt)
        s.caption(X + 12, top + 84, f"Preview: {preview}")

    def presets(top):
        x = X + 12
        for label, f in LABEL_PRESETS:
            x += s.button(x, top + 12, label, "standard", enabled=f != fmt) + 6

    y = section(s, X, y, CW, None, [(98, editor), (56, presets)])
    close(y)
    return y


def general_page(s, px, py):
    """Follows general_settings()."""
    X, CW, y, close = settings_frame(s, px, py, "General")
    y = section(s, X, y, CW, None, [
        item_row(s, X, CW, "Start automatically at login", lambda xr, cy: s.toggler(xr, cy, True)),
        item_row(s, X, CW, "Safety re-check (seconds)", lambda xr, cy: s.input(xr - 90, cy - 16, 90, "60")),
    ])
    y = section(s, X, y, CW, "Popup layout", [
        (40, lambda top: s.radio(X + 12, top + 26, "Status first, settings on their own pages", True)),
        (40, lambda top: s.radio(X + 12, top + 26, "Classic: every setting in one window", False)),
    ])
    x = X + s.button(X, y, "Open config file", "standard") + 8
    s.button(x, y, "Run setup again", "standard")
    y += 32 + 14
    s.button(X, y, "Quit Wi-Fi Watch", "destructive")
    y += 32 + 16
    close(y)
    return y


LABEL_PRESETS = [("Name + IP", "{ssid}  {ip}"), ("Name", "{ssid}"), ("IP", "{ip}"), ("Interface + IP", "{iface} {ip}")]


def render_settings(title, page=settings_popup, label="HomeWiFi  192.168.1.42", alert=True):
    W = 760
    s = Svg()
    panel(s, W, label, alert, 330)
    end = page(s, 20, 50)
    return wrap(s, W, end + 20, title)


def render_panel_styles(title):
    """The panel label with each preset format and each alert look, one panel per row."""
    W = 560
    rows = [
        ("Name + IP (the default)", "HomeWiFi  192.168.1.42", None),
        ("Name only", "HomeWiFi", None),
        ("IP only", "192.168.1.42", None),
        ("Interface + IP", "wlp2s0 192.168.1.42", None),
        ("Not on Wi-Fi (no_ssid_text and no_ip_text)", "no wifi  no ip", None),
        ("Alert, default colours (blinks unless Blink is off)", "CoffeeShop  10.0.0.37", True),
        ("Alert, your own colours (alert_background and alert_text)", "CoffeeShop  10.0.0.37", ("#ffd400", "#111111")),
        ("Alert quieted for an hour", "CoffeeShop  10.0.0.37", "quiet"),
    ]
    s = Svg()
    y = 0
    for caption, label, alert in rows:
        s.caption(16, y + 26, caption)
        y += 34
        panel(s, W, label, alert, 250, y)
        y += 46
    return wrap(s, W, y + 4, title)


def wrap(s, W, H, title):
    head = (f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}" '
            f'font-family="{FONT}" xml:space="preserve">\n  <title>{escape(title)}</title>\n'
            f'  <rect width="{W}" height="{H}" rx="12" fill="#101010"/>\n')
    return head + "\n".join("  " + x for x in s.out if x) + "\n</svg>\n"


STATUS_ALERT = dict(
    alert=True, label="CoffeeShop  10.0.0.37", title="Not a trusted network",
    where="CoffeeShop · 10.0.0.37 · wlp2s0",
    pills=[("✕ Name", False), ("✕ IP range", False), ("✕ Router", False)],
    router="Router 02:00:5e:30:00:01  ·  Access point 02:00:5e:30:00:02",
    switch="Switch to HomeWiFi",
    saved=[("CoffeeShop", "Connected · not trusted", 3, "Disconnect", True),
           ("HomeWiFi", "In range · trusted", 2, None, False),
           ("Phone hotspot", "In range · not trusted", 1, None, False),
           ("OfficeWiFi", "Out of range · trusted", 0, None, False)],
    hover="HomeWiFi",
    notice="",
)

STATUS_WATCH = dict(
    alert=False, label="HomeWiFi  192.168.1.42", title="Not a watched network",
    where="HomeWiFi · 192.168.1.42 · wlp2s0",
    pills=[("✓ Not on the watch list", True)],
    router="Router 02:00:5e:10:00:01  ·  Access point 02:00:5e:10:00:02",
    saved=[("HomeWiFi", "Connected", 3, "Disconnect", True),
           ("OfficeWiFi", "In range", 2, None, False),
           ("CoffeeShop", "Out of range · watched", 0, None, False),
           ("Phone hotspot", "Out of range", 0, None, False)],
    notice="Connected to HomeWiFi.",
)

STATUS_WATCH_ALERT = dict(
    alert=True, label="LabNet  10.0.0.15", title="Watched network",
    where="LabNet · 10.0.0.15 · wlp2s0",
    pills=[("✕ Watched name", False), ("✕ Watched IP range", False)],
    router="Router 02:00:5e:50:00:01  ·  Access point 02:00:5e:50:00:02",
    switch="Switch to HomeWiFi", trust=False,
    saved=[("LabNet", "Connected · watched", 3, "Disconnect", True),
           ("HomeWiFi", "In range", 3, None, False),
           ("OfficeWiFi", "Out of range", 0, None, False)],
    notice="",
)

STATUS_QUIET = dict(STATUS_ALERT, quiet="15:42", hover=None)

STATUS_SWITCHING = dict(STATUS_ALERT, hover=None, connecting="HomeWiFi", notice="Connecting to HomeWiFi…")

if __name__ == "__main__":
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.abspath(__file__))
    files = {
        "popup-alert.svg": render_status(
            STATUS_ALERT, "Wi-Fi Watch popup on an untrusted network: red status card with a cross for name, IP range "
            "and router, a Switch to HomeWiFi button, Trust this network and Quiet for 1 hour, and the saved networks with the mouse over HomeWiFi"),
        "popup-watch-mode.svg": render_status(
            STATUS_WATCH, "Wi-Fi Watch popup in watch mode on HomeWiFi: green status card, saved networks with "
            "HomeWiFi connected, and the message Connected to HomeWiFi"),
        "popup-watch-alert.svg": render_status(
            STATUS_WATCH_ALERT, "Wi-Fi Watch popup in watch mode on the watched network LabNet: red status card "
            "with crosses for the watched name and IP range, Switch to HomeWiFi and Quiet for 1 hour buttons"),
        "popup-quiet.svg": render_status(
            STATUS_QUIET, "Wi-Fi Watch popup with the alert quieted: amber status card saying the alert is quieted "
            "until 15:42 or until the network changes, and an Alert again now button"),
        "popup-switching.svg": render_status(
            STATUS_SWITCHING, "Wi-Fi Watch popup while switching networks: HomeWiFi reads Connecting…, the other "
            "networks and buttons are greyed out until it finishes, and the message Connecting to HomeWiFi…"),
        "panel-styles.svg": render_panel_styles(
            "The Wi-Fi Watch panel label in each preset format (name and IP, name, IP, interface and IP), when not "
            "on Wi-Fi, and when alerting in red, in custom yellow and black, and quieted in amber"),
        "popup-settings-alert.svg": render_settings(
            "Wi-Fi Watch settings, Alert page: Blink on, blink speed 500 milliseconds, and a note on Quiet for 1 hour",
            alert_page),
        "popup-settings-label.svg": render_settings(
            "Wi-Fi Watch settings, Panel label page: the format {ssid} with its preview HomeWiFi, and the preset "
            "buttons Name + IP, Name, IP and Interface + IP",
            lambda s, px, py: label_page(s, px, py, "{ssid}", "HomeWiFi"), "HomeWiFi", False),
        "popup-settings-general.svg": render_settings(
            "Wi-Fi Watch settings, General page: start at login, safety re-check every 60 seconds, the choice of "
            "popup layout, Open config file, Run setup again and Quit Wi-Fi Watch",
            general_page, alert=False),
        "popup-settings.svg": render_settings(
            "Wi-Fi Watch settings, Rules page: trusted-network mode, lists of trusted names, IP ranges and routers "
            "with a button to add this router, matching options, and the Try a network box"),
        "popup-setup.svg": render_setup(
            "Wi-Fi Watch first-run screen on HomeWiFi: trust it and alert everywhere else, alert while on it, "
            "or just show the network name"),
        "popup-classic.svg": render_classic(
            ALERT, "Wi-Fi Watch classic popup on an untrusted network: every setting and the saved-network switcher "
            "in one window"),
    }
    for name, svg in files.items():
        open(f"{out}/{name}", "w").write(svg)
