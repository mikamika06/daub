import argparse
import html
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SITE = ROOT / "site"
BASE = "https://mikamika06.github.io/daub/"
PREFIX = "/daub/"
REPO = "https://github.com/mikamika06/daub"
REL = REPO + "/releases/latest/download/"
INDEXNOW_KEY = "8c4f87f6566fd69834316fa79470503c"
OG_IMAGE = BASE + "og.png"
OG_ALT = "Daub, MS Paint for Mac and Linux: a classic Paint window where Claude has painted The Starry Night through Daub's MCP server"

NAV = [
    ("Paint online", "paint/", ""),
    ("Mac", "ms-paint-for-mac/", "wide"),
    ("Linux", "ms-paint-for-linux/", "wide"),
    ("Agents", "let-an-agent-draw/", ""),
]
SIBLINGS = [
    ("Slipway", "https://github.com/mikamika06/slipway", "GitHub Desktop for Linux"),
    ("Kerf", "https://github.com/mikamika06/kerf", "LosslessCut alternative"),
    ("Terrella", "https://github.com/mikamika06/terrella", "Google Earth Pro alternative"),
    ("Wherry", "https://github.com/mikamika06/wherry", "FileZilla alternative"),
    ("Ingot", "https://github.com/mikamika06/ingot", "Rufus for Mac and Linux"),
]
PAGES = [
    "index.html",
    "ms-paint-for-mac.html",
    "ms-paint-for-linux.html",
    "let-an-agent-draw.html",
    "vs-jspaint.html",
    "paint.html",
]

SOFTWARE = {
    "@context": "https://schema.org",
    "@type": "SoftwareApplication",
    "name": "Daub",
    "description": "Classic MS Paint for Mac and Linux in one small native program, with a built-in MCP server so AI agents can draw. Also runs in the browser.",
    "applicationCategory": "DesignApplication",
    "applicationSubCategory": "Paint program",
    "operatingSystem": "macOS 11 or later, Linux (x86_64), Windows (x86_64), web browser",
    "softwareVersion": "0.1.0",
    "fileSize": "3.3 MB (macOS zip); 4.6 MB (Linux tar.gz)",
    "downloadUrl": REPO + "/releases/latest",
    "installUrl": BASE + "ms-paint-for-mac/",
    "offers": {"@type": "Offer", "price": "0", "priceCurrency": "USD"},
    "isAccessibleForFree": True,
    "license": REPO + "/blob/main/LICENSE",
    "url": BASE,
    "sameAs": [REPO],
    "image": OG_IMAGE,
    "screenshot": ["https://raw.githubusercontent.com/mikamika06/daub/main/demo/zoom-grid.png"],
    "featureList": "16 classic Paint tools, 28-colour palette, 200 steps of undo, PNG, JPEG, BMP and GIF, pixel grid up to 1600%, MCP server with 22 drawing tools",
    "author": {"@type": "Person", "name": "mikamika06", "url": "https://github.com/mikamika06"},
}
WEBAPP = {
    "@context": "https://schema.org",
    "@type": "WebApplication",
    "name": "Daub in the browser",
    "applicationCategory": "DesignApplication",
    "browserRequirements": "Requires WebGL",
    "url": BASE + "paint/",
    "offers": {"@type": "Offer", "price": "0", "priceCurrency": "USD"},
}


def esc(s):
    return html.escape(s, quote=True)


def text_of(s):
    s = re.sub(r"<[^>]+>", "", s)
    return re.sub(r"\s+", " ", html.unescape(s)).strip()


def git_date(path):
    try:
        out = subprocess.run(["git", "log", "-1", "--format=%cs", "--", str(path)], cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip()
    except (subprocess.CalledProcessError, FileNotFoundError):
        out = ""
    if not out:
        out = subprocess.run(["date", "-u", "+%Y-%m-%d"], capture_output=True, text=True).stdout.strip()
    return out


def read_page(path):
    raw = path.read_text(encoding="utf-8")
    m = re.match(r"---\n(.*?)\n---\n(.*)", raw, re.S)
    return json.loads(m.group(1)), m.group(2)


def faq_jsonld(body):
    items = []
    for m in re.finditer(r"<details>\s*<summary>([^<]*)</summary>\s*<div class=\"ans\">(.*?)</div>\s*</details>", body, re.S):
        items.append({"@type": "Question", "name": text_of(m.group(1)), "acceptedAnswer": {"@type": "Answer", "text": text_of(m.group(2))}})
    if not items:
        return None
    return {"@context": "https://schema.org", "@type": "FAQPage", "mainEntity": items}


def crumbs_jsonld(meta):
    return {
        "@context": "https://schema.org",
        "@type": "BreadcrumbList",
        "itemListElement": [
            {"@type": "ListItem", "position": 1, "name": "Daub", "item": BASE},
            {"@type": "ListItem", "position": 2, "name": meta["crumb"], "item": BASE + meta["path"]},
        ],
    }


def head(meta, css, ld):
    url = BASE + meta["path"]
    og_title = meta.get("og_title", meta["title"])
    og_desc = meta.get("og_description", meta["description"])
    robots = '<meta name="robots" content="noindex">\n' if meta.get("noindex") else ""
    canonical = "" if meta.get("noindex") else f'<link rel="canonical" href="{url}">\n'
    pre = "".join(f'<link rel="preload" href="{PREFIX}{p}" as="image" fetchpriority="high">\n' for p in meta.get("preload", []))
    scripts = "".join(f'<script type="application/ld+json">{json.dumps(x, ensure_ascii=False, separators=(",", ":"))}</script>\n' for x in ld)
    return f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{esc(meta["title"])}</title>
<meta name="description" content="{esc(meta["description"])}">
{robots}{canonical}<meta name="theme-color" content="#060b1d">
<link rel="icon" href="{PREFIX}favicon.svg" type="image/svg+xml">
<link rel="icon" href="{PREFIX}favicon.png" type="image/png" sizes="64x64">
<link rel="preload" href="{PREFIX}assets/outfit-latin.woff2" as="font" type="font/woff2" crossorigin>
{pre}<meta property="og:type" content="website">
<meta property="og:site_name" content="Daub">
<meta property="og:title" content="{esc(og_title)}">
<meta property="og:description" content="{esc(og_desc)}">
<meta property="og:url" content="{url}">
<meta property="og:image" content="{OG_IMAGE}">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="{esc(OG_ALT)}">
<meta name="twitter:card" content="summary_large_image">
<meta name="twitter:title" content="{esc(og_title)}">
<meta name="twitter:description" content="{esc(og_desc)}">
<meta name="twitter:image" content="{OG_IMAGE}">
<meta name="twitter:image:alt" content="{esc(OG_ALT)}">
<script>document.documentElement.classList.add("js")</script>
{scripts}<style>{css}</style>
<script data-goatcounter="https://mikamika06.goatcounter.com/count" async src="https://gc.zgo.at/count.js"></script>
</head>
"""


def topbar(meta):
    links = []
    for label, path, cls in NAV:
        cur = ' aria-current="page"' if meta["path"] == path else ""
        c = f' class="{cls}"' if cls else ""
        links.append(f'<a href="{PREFIX}{path}"{c}{cur}>{label}</a>')
    links.append(f'<a href="{REPO}">GitHub</a>')
    return f"""<a class="skip" href="#main">Skip to content</a>
<header class="top"><div class="wrap"><a class="brand" href="{PREFIX}"><img src="{PREFIX}favicon.png" width="28" height="28" alt="">Daub</a><nav class="nav" aria-label="Site">{"".join(links)}</nav></div></header>
"""


def footer():
    sib = "".join(f'<li><a href="{u}">{n}, {d}</a></li>' for n, u, d in SIBLINGS)
    return f"""<footer class="foot"><div class="wrap">
<div class="cols">
<div><a class="brand" href="{PREFIX}"><img src="{PREFIX}favicon.png" width="28" height="28" alt="">Daub</a><p style="margin-top:14px;max-width:26em">Classic MS Paint for Mac and Linux, with an MCP server so your AI agent can draw. Free and open source under the MIT licence.</p></div>
<div><h2>Daub</h2><ul>
<li><a href="{PREFIX}paint/">Paint online in your browser</a></li>
<li><a href="{PREFIX}ms-paint-for-mac/">MS Paint for Mac</a></li>
<li><a href="{PREFIX}ms-paint-for-linux/">MS Paint for Linux</a></li>
<li><a href="{PREFIX}let-an-agent-draw/">Let an AI agent draw</a></li>
<li><a href="{PREFIX}vs-jspaint/">Daub vs JS Paint</a></li>
<li><a href="{REPO}">Source on GitHub</a></li>
<li><a href="{REPO}/releases/latest">All downloads</a></li>
</ul></div>
<div><h2>More small native apps</h2><ul>{sib}</ul></div>
</div>
<p class="legal">Daub is not affiliated with Microsoft. Paint is a trademark of Microsoft; Daub's name, icons and code are its own.</p>
</div></footer>
"""


def agent_svg():
    s = 1.1
    pts = [(0, 0), (0, 15), (4, 11.5), (7, 17.5), (9.5, 16.5), (6.5, 10.5), (11.5, 10.5)]
    p = [(x * s + 1, y * s + 1) for x, y in pts]
    poly = lambda idx: " ".join(f"{p[i][0]:.2f},{p[i][1]:.2f}" for i in idx)
    return (
        '<div class="agent" aria-hidden="true"><svg width="16" height="23" viewBox="0 0 16 23">'
        f'<polygon points="{poly([0, 1, 2, 3, 4, 5, 6])}" fill="#ff8000" stroke="#000" stroke-width="1" stroke-linejoin="round"/></svg>'
        '<span class="agent-label">claude-code</span></div>'
    )


def expand(body):
    body = body.replace("{{AGENT}}", agent_svg())
    body = body.replace("{{P}}", PREFIX).replace("{{REL}}", REL).replace("{{REPO}}", REPO)
    return body


def build_page(src, out, css, dates):
    meta, body = read_page(src)
    body = expand(body)
    ld = []
    if meta["path"] == "":
        ld.append(SOFTWARE)
    if meta.get("app"):
        ld.append(WEBAPP)
    if meta.get("crumb"):
        ld.append(crumbs_jsonld(meta))
    fq = faq_jsonld(body)
    if fq:
        ld.append(fq)
    h1 = re.findall(r"<h1[\s>]", body)
    if len(h1) != 1:
        sys.exit(f"{src.name}: expected one h1, found {len(h1)}")
    if not (len(meta["title"]) <= 60):
        sys.exit(f"{src.name}: title is {len(meta['title'])} characters")
    if not (140 <= len(meta["description"]) <= 155):
        sys.exit(f"{src.name}: description is {len(meta['description'])} characters")
    if meta.get("app"):
        page = head(meta, css, ld) + "<body class=\"app\">\n" + body + "\n</body>\n</html>\n"
    else:
        page = head(meta, css, ld) + "<body>\n" + topbar(meta) + '<main id="main">\n' + body + "\n</main>\n" + footer() + f'<script type="module" src="{PREFIX}assets/site.js"></script>\n</body>\n</html>\n'
    dest = out / meta["path"] / "index.html" if meta["path"] else out / "index.html"
    if meta.get("file"):
        dest = out / meta["file"]
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_text(page, encoding="utf-8")
    if not meta.get("noindex"):
        dates.append((BASE + meta["path"], git_date(src)))
    return meta


def css_min(s):
    s = re.sub(r"/\*.*?\*/", "", s, flags=re.S)
    s = re.sub(r"\s*\n\s*", "", s)
    return s


def check_assets(out):
    missing = []
    for f in out.rglob("*.html"):
        text = f.read_text(encoding="utf-8")
        refs = re.findall(r'(?:src|href|poster)="(/daub/[^"#?]*)', text)
        refs += re.findall(r"url\((/daub/[^)\"']*)\)", text)
        refs += [u for s in re.findall(r'srcset="([^"]*)"', text) for u in re.findall(r"(/daub/\S+)", s)]
        refs += [u.replace(BASE, PREFIX) for u in re.findall(r'content="(' + re.escape(BASE) + r'[^"#?]*)"', text)]
        for r in refs:
            p = out / r[len(PREFIX):]
            if r.endswith("/"):
                p = p / "index.html"
            if not p.exists():
                missing.append(f"{f.relative_to(out)} -> {r}")
    for f in out.rglob("*.js"):
        for r in re.findall(r'"(/daub/[^"]+)"', f.read_text(encoding="utf-8")):
            if not (out / r[len(PREFIX):]).exists():
                missing.append(f"{f.relative_to(out)} -> {r}")
    css = (SITE / "static/assets/daub.css").read_text(encoding="utf-8")
    for r in re.findall(r"url\((/daub/[^)]+)\)", css):
        if not (out / r[len(PREFIX):]).exists():
            missing.append(f"daub.css -> {r}")
    return missing


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default="_site")
    ap.add_argument("--pkg", default="web/pkg")
    ap.add_argument("--require-pkg", action="store_true")
    a = ap.parse_args()
    out = (ROOT / a.out).resolve()
    if out.exists():
        shutil.rmtree(out)
    shutil.copytree(SITE / "static", out)
    shutil.copy(ROOT / "demo/starry-night.json", out / "assets/starry-night.json")
    shutil.copy(ROOT / "web/social-preview.png", out / "social-preview.png")
    pkg = ROOT / a.pkg
    if pkg.is_dir():
        shutil.copytree(pkg, out / "pkg")
    elif a.require_pkg:
        sys.exit(f"{pkg} is missing: run scripts/build-web.sh first")
    else:
        print(f"note: {pkg} not found, /paint/ will not start without it", file=sys.stderr)
    css = css_min((SITE / "static/assets/daub.css").read_text(encoding="utf-8"))
    dates = []
    for name in PAGES:
        build_page(SITE / "pages" / name, out, css, dates)
    build_page(SITE / "pages/404.html", out, css, [])
    (out / f"{INDEXNOW_KEY}.txt").write_text(INDEXNOW_KEY + "\n", encoding="utf-8")
    urls = "".join(f"<url><loc>{u}</loc><lastmod>{d}</lastmod></url>\n" for u, d in dates)
    (out / "sitemap.xml").write_text(f'<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n{urls}</urlset>\n', encoding="utf-8")
    shutil.copy(SITE / "llms.txt", out / "llms.txt")
    (out / ".nojekyll").write_text("", encoding="utf-8")
    missing = check_assets(out)
    if not (a.require_pkg or pkg.is_dir()):
        missing = [m for m in missing if "/daub/pkg/" not in m]
    if missing:
        sys.exit("missing assets:\n" + "\n".join(missing))
    print(f"built {len(dates)} pages into {out}")


if __name__ == "__main__":
    main()
