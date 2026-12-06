"""Generates the SVG diagrams for 04-tech-plan.md and 05-build-plan.md.
Run: python3 docs/diagrams/build.py"""
from html import escape
from pathlib import Path

OUT = Path(__file__).parent
FONT = "-apple-system, BlinkMacSystemFont, 'Segoe UI', Helvetica, Arial, sans-serif"
INK, INK2, LINE, EDGE = "#37352F", "#787774", "#E3E2DE", "#A5A29C"
KINDS = {  # fill, stroke, title colour, sub colour
    "box": ("#F7F6F3", "#E3E2DE", INK, INK2),
    "blue": ("#E7F2FB", "#B9D7F1", "#1F5F99", "#4A7FB0"),
    "store": ("#FBF3DB", "#EADBA9", "#6B5216", "#8C7536"),
    "ask": ("#FBEBDE", "#EFCBA9", "#7A4A1C", "#9A6A3E"),
    "good": ("#E8F1EC", "#BBD7C6", "#2D5E43", "#55806A"),
    "bad": ("#FCE9E7", "#F0C0BA", "#8A2E27", "#A5544D"),
    "start": (INK, INK, "#FFFFFF", "#D3D1CB"),
}


def tw(text, size):  # rough text width
    return len(text) * size * 0.56


class D:
    def __init__(self, w, h):
        self.w, self.h, self.n = w, h, {}
        self.back, self.mid, self.front = [], [], []

    def group(self, x, y, w, h, label):
        self.back.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="14" fill="#FBFBFA" stroke="{LINE}" stroke-dasharray="4 4"/>'
                         f'<text x="{x+16}" y="{y+22}" font-size="11" font-weight="600" letter-spacing=".06em" fill="{INK2}">{escape(label.upper())}</text>')

    def node(self, id, x, y, w, h, text, kind="box"):
        self.n[id] = (x, y, w, h)
        fill, stroke, c1, c2 = KINDS[kind]
        out = []
        if kind == "store":  # cylinder
            r = 6
            out.append(f'<path d="M{x},{y+r} A{w/2},{r} 0 0 1 {x+w},{y+r} V{y+h-r} A{w/2},{r} 0 0 1 {x},{y+h-r} Z" fill="{fill}" stroke="{stroke}"/>'
                       f'<path d="M{x},{y+r} A{w/2},{r} 0 0 0 {x+w},{y+r}" fill="none" stroke="{stroke}"/>')
        else:
            rx = h / 2 if kind == "start" else 9
            out.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{fill}" stroke="{stroke}"/>')
        lines = text.split("\n")
        total = 17 + (len(lines) - 1) * 15
        ty = y + h / 2 - total / 2 + 13 + (4 if kind == "store" else 0)
        for i, ln in enumerate(lines):
            size, weight, col = (13, 600, c1) if i == 0 else (11.5, 400, c2)
            out.append(f'<text x="{x+w/2}" y="{ty + (0 if i == 0 else 2 + i*15)}" text-anchor="middle" font-size="{size}" font-weight="{weight}" fill="{col}">{escape(ln)}</text>')
        self.front.append("".join(out))

    def p(self, id, side, off=0):
        x, y, w, h = self.n[id]
        return {"l": (x, y + h/2 + off), "r": (x + w, y + h/2 + off),
                "t": (x + w/2 + off, y), "b": (x + w/2 + off, y + h)}[side]

    def edge(self, pts, label=None, dash=False, both=False, lpos=None, color=EDGE):
        d, r = f"M{pts[0][0]},{pts[0][1]}", 8
        for i in range(1, len(pts) - 1):
            (ax, ay), (bx, by), (cx, cy) = pts[i-1], pts[i], pts[i+1]
            def toward(px, py, qx, qy, k):
                dist = max(abs(qx-px), abs(qy-py)) or 1
                k = min(k, dist/2)
                return px + (qx-px)/dist*k, py + (qy-py)/dist*k
            p1, p2 = toward(bx, by, ax, ay, r), toward(bx, by, cx, cy, r)
            d += f" L{p1[0]},{p1[1]} Q{bx},{by} {p2[0]},{p2[1]}"
        d += f" L{pts[-1][0]},{pts[-1][1]}"
        attrs = ' stroke-dasharray="5 4"' if dash else ""
        start = ' marker-start="url(#a)"' if both else ""
        self.mid.append(f'<path d="{d}" fill="none" stroke="{color}" stroke-width="1.5"{attrs}{start} marker-end="url(#a)"/>')
        if label:
            if lpos is None:
                segs = list(zip(pts, pts[1:]))
                (ax, ay), (bx, by) = max(segs, key=lambda s: abs(s[1][0]-s[0][0]) + abs(s[1][1]-s[0][1]))
                lpos = ((ax+bx)/2, (ay+by)/2)
            self.label(lpos[0], lpos[1], label)

    def label(self, x, y, text, bg="#FFFFFF"):
        lines = text.split("\n")
        w = max(tw(l, 11) for l in lines) + 12
        h = len(lines) * 14 + 6
        self.front.append(f'<rect x="{x-w/2}" y="{y-h/2}" width="{w}" height="{h}" rx="5" fill="{bg}"/>' + "".join(
            f'<text x="{x}" y="{y-h/2+14+i*14}" text-anchor="middle" font-size="11" fill="{INK2}">{escape(l)}</text>' for i, l in enumerate(lines)))

    def raw(self, s, layer="front"):
        getattr(self, layer).append(s)

    def save(self, name):
        svg = (f'<svg xmlns="http://www.w3.org/2000/svg" width="{self.w}" height="{self.h}" viewBox="0 0 {self.w} {self.h}" font-family="{FONT}">'
               f'<defs><marker id="a" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">'
               f'<path d="M0,1 L9,5 L0,9 z" fill="{EDGE}"/></marker></defs>'
               f'<rect x=".5" y=".5" width="{self.w-1}" height="{self.h-1}" rx="16" fill="#FFFFFF" stroke="#EDECE9"/>'
               + "".join(self.back + self.mid + self.front) + "</svg>")
        (OUT / f"{name}.svg").write_text(svg)


def seq(name, parts, steps, gap=230, lane_w=170):
    """Sequence diagram. steps: ('m', a, b, text[, dash]) | ('self', a, text) | ('note', a, b, text) | ('frame', label, n_steps)"""
    rows = sum(1 for s in steps if s[0] != "frame") + sum(1 for s in steps if s[0] == "frame")
    xs = {p: 30 + lane_w/2 + i*gap for i, p in enumerate(parts)}
    w = int(30*2 + lane_w + gap*(len(parts)-1) + 60)
    h = 100 + rows*46 + 40
    d = D(w, h)
    for p, x in xs.items():
        d.node(p, x - lane_w/2, 24, lane_w, 40, p, "start")
        d.raw(f'<line x1="{x}" y1="64" x2="{x}" y2="{h-24}" stroke="{LINE}" stroke-width="1.5" stroke-dasharray="3 5"/>', "back")
    y = 104
    for s in steps:
        if s[0] == "frame":
            y += 30
            continue
        if s[0] == "m":
            a, b, text = xs[s[1]], xs[s[2]], s[3]
            dash = len(s) > 4 and s[4]
            d.edge([(a, y), (b + (-6 if b > a else 6), y)], dash=dash)
            d.label((a+b)/2, y - 13, text)
        elif s[0] == "self":
            x = xs[s[1]]
            d.edge([(x, y - 10), (x + 28, y - 10), (x + 28, y + 8), (x + 6, y + 8)])
            d.raw(f'<text x="{x+38}" y="{y+3}" font-size="11" fill="{INK2}">{escape(s[2])}</text>')
        elif s[0] == "note":
            a, b = sorted((xs[s[1]], xs[s[2]]))
            d.raw(f'<rect x="{a-70}" y="{y-16}" width="{b-a+140}" height="28" rx="7" fill="#FBF3DB" stroke="#EADBA9"/>'
                  f'<text x="{(a+b)/2}" y="{y+2}" text-anchor="middle" font-size="11.5" fill="#6B5216">{escape(s[3])}</text>')
        y += 46
    # frames: draw around the next n message rows
    yy, i = 104, 0
    for s in steps:
        if s[0] == "frame":
            top = yy - 6
            bottom = yy + s[2]*46 + 8
            d.raw(f'<rect x="18" y="{top}" width="{w-36}" height="{bottom-top}" rx="10" fill="none" stroke="#B9D7F1" stroke-width="1.5"/>'
                  f'<rect x="18" y="{top}" width="{tw(s[1], 11)+26}" height="22" rx="10" fill="#E7F2FB"/>'
                  f'<text x="31" y="{top+15}" font-size="11" font-weight="600" fill="#1F5F99">{escape(s[1])}</text>', "back")
            yy += 30
        else:
            yy += 46
    d.save(name)


# Tech plan (docs/04-tech-plan.md)

# Section 1. System
d = D(980, 510)
d.node("agents", 365, 26, 250, 44, "Claude Code · Amp", "ask")
d.node("mac", 30, 110, 290, 68, "Mac app\ngpui-kit + gpui-fast\nMind block editor", "blue")
d.node("cli", 365, 110, 250, 68, "mind CLI · mind mcp\nrmcp")
d.node("ios", 660, 110, 290, 68, "iPhone app\nUICollectionView + UITextView\nSwiftUI for other screens", "blue")
d.group(30, 228, 920, 150, "mind-core · Rust · all logic")
for i, (k, t) in enumerate([
        ("doc", "Edit model\nplain operations\nundo"),
        ("md", "Markdown\ncomrak · yaml-edit\ndiffy merge"),
        ("idx", "Index and search\nSQLite FTS5\nfrizbee"),
        ("hl", "Code colours\ntree-sitter"),
        ("sync", "Sync\nobject_store · age")]):
    d.node(k, 46 + i * 180, 264, 166, 92, t)
d.node("vault", 226, 424, 166, 62, "Vault folder\nMarkdown · Git", "store")
d.node("db", 406, 424, 166, 62, "index.db · state.db\non each device", "store")
d.node("s3", 766, 424, 166, 62, "S3 bucket\nciphertext only", "store")
d.edge([d.p("agents", "b"), d.p("cli", "t")], "MCP")
d.edge([d.p("mac", "b"), (175, 228)], "Rust calls")
d.edge([d.p("cli", "b"), (490, 228)])
d.edge([d.p("ios", "b"), (805, 228)], "BoltFFI")
d.edge([d.p("md", "b"), d.p("vault", "t")], both=True)
d.edge([d.p("idx", "b"), d.p("db", "t")], both=True)
d.edge([d.p("sync", "b"), d.p("s3", "t")], both=True)
d.save("1-system")

# Section 3. Write path
seq("3-write", ["Writer", "state.db", "Page file", "Open app"], [
    ("note", "Writer", "Page file", "The writer is the app or mind mcp. Both use this one path."),
    ("m", "Writer", "state.db", "begin write transaction"),
    ("m", "Writer", "Page file", "read the file bytes"),
    ("self", "Writer", "bytes differ? merge on text_before"),
    ("self", "Writer", "merge fails? second file"),
    ("m", "Writer", "Page file", "write a temp file, rename it"),
    ("m", "Writer", "state.db", "agent_changes row, commit"),
    ("m", "Page file", "Open app", "file watcher event", True),
    ("self", "Open app", "show, mark"),
])

# Section 4. Sync
seq("4-sync", ["Mac", "S3 bucket", "iPhone"], [
    ("self", "Mac", "3 s with no typing: encrypt the page (age)"),
    ("m", "Mac", "S3 bucket", "put the object, random name"),
    ("m", "Mac", "S3 bucket", "create log/000042 only if it is free"),
    ("m", "S3 bucket", "Mac", "not free? read the newer entries, merge, try 000043", True),
    ("frame", "When the iPhone app opens", 4),
    ("m", "iPhone", "S3 bucket", "list the log after my last entry"),
    ("m", "S3 bucket", "iPhone", "entries: page path + object name", True),
    ("m", "iPhone", "S3 bucket", "get the objects: text first, images on demand"),
    ("self", "iPhone", "decrypt, merge, save"),
], gap=330)

# Section 5. One key, one frame
d = D(980, 310)
d.group(20, 36, 940, 118, "UI thread · one frame is less than 8.3 ms")
d.node("key", 40, 76, 130, 56, "Key event", "start")
d.node("op", 210, 76, 170, 56, "Model operation\nless than 0.1 ms", "blue")
d.node("shape", 420, 76, 180, 56, "Shape text\nthe changed block only", "blue")
d.node("draw", 640, 76, 180, 56, "Draw\nblocks on screen only", "blue")
d.node("frame", 860, 76, 80, 56, "Frame", "good")
for a, b in [("key", "op"), ("op", "shape"), ("shape", "draw"), ("draw", "frame")]:
    d.edge([d.p(a, "r"), d.p(b, "l")])
d.group(20, 186, 940, 104, "Background threads · never on the UI thread")
for i, t in enumerate(["Save file\nwithin 1 s", "Parse\nMarkdown", "Index", "Highlight\ncode", "Sync"]):
    d.node(f"bg{i}", 40 + i * 182, 220, 160, 50, t)
d.edge([d.p("op", "b"), (295, 186)], "after the frame", dash=True, lpos=(295, 170))
d.save("5-frame")

# Section 6. Milestones
d = D(980, 190)
d.group(12, 26, 800, 140, "v1")
for i, (t, kind) in enumerate([
        ("M0 Core\nS1–S6, S9\n+ speed tests", "box"),
        ("M1 Mac editor\nE1–E11, E19, L1–L3\nN1–N4, N17–N19, P1", "box"),
        ("M2 Agents\nA1, A3–A6", "box"),
        ("M3 Databases\nD1–D4\nquery tool (A1)", "box"),
        ("M4 iPhone + sync\neditor: M1 + M3\nY1–Y4", "good"),
        ("M5 After v1\nShould items\nin-app AI first", "ask")]):
    d.node(f"m{i}", 24 + i * 158 + (18 if i == 5 else 0), 62, 140, 84, t, kind)  # M5 sits outside the v1 group
for i in range(5):
    d.edge([d.p(f"m{i}", "r"), d.p(f"m{i+1}", "l")])
d.save("6-milestones")

# Build plan (docs/05-build-plan.md): lanes by phase
d = D(980, 474)
COLS = [(110, 100, "Phase 0\n3 tasks"), (226, 190, "Phase 1\n12 tasks"), (432, 190, "Phase 2\n17 tasks"),
        (638, 190, "Phase 3\n7 tasks"), (844, 116, "Phase 4\n1 task")]
ROWS = {"Core": 84, "Mac app": 174, "Agent tools": 264, "iPhone": 354}
for i, (x, w, t) in enumerate(COLS):
    d.node(f"w{i}", x, 22, w, 44, t, "start")
for t, y in ROWS.items():
    d.raw(f'<text x="24" y="{y+42}" font-size="12" font-weight="600" fill="{INK2}">{t}</text>')
d.node("found", 110, 84, 100, 346, "Foundation\nworkspace\ncontract\ntest data", "ask")
for col, row, t, kind in [
        (1, "Core", "Core modules\nMarkdown · model · merge\nwrite path · index · find", "box"),
        (1, "Mac app", "Editor, first part\nspeed test · theme", "blue"),
        (2, "Core", "Databases · Sync\nno UI", "box"),
        (2, "Mac app", "Editor · App shell\nall M1 features", "blue"),
        (2, "Agent tools", "CLI · mind mcp\npermissions", "box"),
        (2, "iPhone", "Bridge\nkeyboard test", "blue"),
        (3, "Mac app", "Database views\nsync and agent controls", "blue"),
        (3, "Agent tools", "Query database tool", "box"),
        (3, "iPhone", "Editor · screens\ndatabase views", "blue")]:
    d.node(f"{col}{row}", COLS[col][0], ROWS[row], COLS[col][1], 76, t, kind)
d.node("v1", 844, 84, 116, 346, "v1 checks\nPRD section 6", "good")
for x, t in [(218, "Contract review"), (424, "Gate M0"), (630, "Gate M1"), (836, "Gate M2–M4")]:
    d.raw(f'<line x1="{x}" y1="76" x2="{x}" y2="438" stroke="{EDGE}" stroke-width="1.5" stroke-dasharray="3 5"/>', "back")
    d.label(x, 452, t)
d.save("build-phases")
