#!/usr/bin/env python3
"""Builds assets/distros.txt from fastfetch's logos.

    git clone --depth 1 https://github.com/fastfetch-cli/fastfetch
    tools/distros.py fastfetch

Each logo is a line "%logo colours | name | alias..." followed by its art with ${c1}-style markers.
Colours are rrggbb, or - for the terminal's own text colour.
"""
import re
import sys
import unicodedata
from pathlib import Path

# The terminal's 16 colours have no fixed values, and spinning needs some to darken.
NAMED = dict(
    BLACK="5c5c66", RED="e0483e", GREEN="4fb84a", YELLOW="e3b52c", BLUE="4a86e8", MAGENTA="b565d8",
    CYAN="35b5c5", WHITE="dcdce0", LIGHT_BLACK="80808a", LIGHT_RED="ff6e64", LIGHT_GREEN="7ee07a",
    LIGHT_YELLOW="ffe066", LIGHT_BLUE="7aaeff", LIGHT_MAGENTA="dc92f5", LIGHT_CYAN="6fe3ee", LIGHT_WHITE="ffffff",
)
ANSI = ("BLACK RED GREEN YELLOW BLUE MAGENTA CYAN WHITE LIGHT_BLACK LIGHT_RED LIGHT_GREEN LIGHT_YELLOW "
        "LIGHT_BLUE LIGHT_MAGENTA LIGHT_CYAN LIGHT_WHITE").split()


def indexed(n):
    if n < 16:
        return NAMED[ANSI[n]]
    if n > 231:
        return f"{8 + (n - 232) * 10:02x}" * 3
    n -= 16
    return "".join(f"{(0, 95, 135, 175, 215, 255)[i]:02x}" for i in (n // 36, n // 6 % 6, n % 6))


def color(kind, value):
    if kind == "FG_RGB":
        out = "".join(f"{int(v):02x}" for v in value.split(";"))
    elif kind == "FG_256":
        out = indexed(int(value))
    else:
        return NAMED.get(kind.removeprefix("FG_"), "-")
    # Black would not show on a dark terminal.
    return NAMED["BLACK"] if max(bytes.fromhex(out)) < 50 else out


def art(text):
    text = re.sub(r"\x1b\[[\d;]*[A-Za-z]", "", text).replace("\r", "").replace("\t", "    ")
    # Blank braille and no-break spaces are as empty as a space.
    text = text.replace("\u2800", " ").replace("\u00a0", " ")
    text = re.sub(r"\$(\$|[1-9])", lambda m: "$" if m[1] == "$" else "${c%s}" % m[1], text)
    lines = [line.rstrip() for line in text.split("\n")]
    blank = lambda line: not re.sub(r"\$\{c\d\}", "", line).strip()
    while lines and blank(lines[-1]):
        lines.pop()
    first = next((i for i, line in enumerate(lines) if not blank(line)), 0)
    # Colour changes on dropped blank lines still count.
    dropped = "".join(re.findall(r"\$\{c\d\}", "".join(lines[:first])))
    lines = lines[first:]
    if lines:
        lines[0] = (re.findall(r"\$\{c\d\}", dropped) or ["${c1}"])[-1] + lines[0]
    return "\n".join(lines)


def main():
    root = Path(sys.argv[1]) / "src/logo/ascii"
    files = {re.sub(r"\W", "_", p.stem).upper(): p for p in root.glob("*/*.txt")}
    seen, out = set(), []
    skip = lambda name, why: print(f"skipped {name}: {why}", file=sys.stderr)
    for inc in sorted(root.glob("*.inc")):
        for entry in inc.read_text().split("#ifdef ")[1:]:
            names = re.findall(r'"([^"]+)"', re.search(r"\.names = \{(.*?)\}", entry, re.S)[1])
            path = files.get(re.search(r"\.lines = FASTFETCH_DATATEXT_LOGO_(\w+)", entry)[1])
            if not path:
                skip(names[0], "no art file")
                continue
            block = re.sub(r"//.*", "", re.search(r"\.colors = \{(.*?)\}", entry, re.S)[1])
            colors = [color(*m) for m in re.findall(r'FF_COLOR_(\w+)(?: "([\d;]+)")?', block)][:9]
            text = art(path.read_text())
            wide = {c for c in text if unicodedata.east_asian_width(c) in "WF" or unicodedata.combining(c) or c != "\n" and unicodedata.category(c)[0] == "C"}
            if wide or not text:
                skip(names[0], f"characters that are not one column wide: {wide}")
                continue
            key = lambda n: re.sub(r"[ _-]", "", n.lower())
            new = [n for i, n in enumerate(names) if key(n) not in seen | {key(m) for m in names[:i]}]
            if not new:
                skip(names[0], "name already taken")
                continue
            seen |= {key(n) for n in new}
            assert not any("|" in n for n in new) and "\n%logo " not in "\n" + text
            out.append(f"%logo {' '.join(colors)} | {' | '.join(new)}\n{text}\n")
    Path(__file__).parent.parent.joinpath("assets/distros.txt").write_text("".join(out))
    print(len(out), "logos")


main()
