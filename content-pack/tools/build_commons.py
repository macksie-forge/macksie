#!/usr/bin/env python3
"""Build the Ivy (films) and Harp (recordings) manifests from Wikimedia Commons.

Nothing is downloaded: each entry records the file page, the direct file
URL, the size, and the license exactly as Commons' own structured data
states it. An entry is kept only when that license is public domain,
CC0, CC BY or CC BY-SA (named as such), the file is real audio/video,
and the title is not already on the entrance's founding shelf.
  python3 -I build_commons.py <pack-dir>
"""
import time, datetime, html, json, os, re, sys, urllib.parse, urllib.request

API = "https://commons.wikimedia.org/w/api.php"
UA = {"User-Agent": "macksie-content-pack-builder"}
TODAY = datetime.date.today().isoformat()
OK = re.compile(r"^(public domain|pd[- ]|cc0|cc by(-sa)? \d)", re.I)
# Already on the founding shelf (library.js) — not repeated here.
SHELF_TITLES = ("nosferatu","caligari","potemkin","man with a movie camera","the kid","steamboat bill","phantom of the opera",
 "great train robbery","thief of bagdad","lost world","white zombie","gulliver","his girl friday","dementia 13",
 "little shop of horrors","sym_9","ballade no. 1","nocturne-op-55","well tempered clavier","goldberg variations, aria",
 "italian concerto","symphony no. 40","pathetique")

def call(params):
    url = API + "?" + urllib.parse.urlencode({**params, "format": "json"})
    for wait in (2, 8, 20, 45, 90):
        time.sleep(wait if wait > 2 else 1.2)
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=60) as r:
                return json.load(r)
        except urllib.error.HTTPError as e:
            if e.code != 429: raise
    raise RuntimeError("Commons kept answering 429")

def strip(s): return html.unescape(re.sub(r"<[^>]+>", "", s or "")).strip()

def search(term, ns=6, limit=50):
    d = call({"action": "query", "list": "search", "srsearch": term, "srnamespace": ns, "srlimit": limit})
    return [h["title"] for h in d["query"]["search"]]

def info(titles):
    out = {}
    for i in range(0, len(titles), 25):
        d = call({"action": "query", "titles": "|".join(titles[i:i+25]), "prop": "imageinfo",
                  "iiprop": "url|size|mime|mediatype|extmetadata"})
        for p in d["query"]["pages"].values():
            if "imageinfo" in p: out[p["title"]] = p["imageinfo"][0]
    return out

def collect(queries, want, cap, min_bytes=0, max_bytes=None):
    seen, items = set(), []
    for q in queries:
        titles = [t for t in search(q) if t not in seen]
        seen.update(titles)
        for title, ii in info(titles).items():
            if len(items) >= cap: break
            if ii.get("mediatype") != want: continue
            if any(s in title.lower() for s in SHELF_TITLES): continue
            em = ii.get("extmetadata", {})
            lic = strip(em.get("LicenseShortName", {}).get("value"))
            if not OK.match(lic): continue
            size = ii.get("size", 0)
            if size < min_bytes or (max_bytes and size > max_bytes): continue
            artist = strip(em.get("Artist", {}).get("value")) or "Unknown"
            desc = strip(em.get("ImageDescription", {}).get("value"))[:300]
            date = strip(em.get("DateTimeOriginal", {}).get("value") or em.get("DateTime", {}).get("value"))[:40]
            items.append({"id": re.sub(r"[^a-z0-9]+", "-", title[5:].rsplit(".", 1)[0].lower()).strip("-")[:60],
                "title": title[5:].rsplit(".", 1)[0], "creator": artist[:120], "date": date, "description": desc,
                "license": lic, "license_url": strip(em.get("LicenseUrl", {}).get("value")),
                "license_basis": f"Wikimedia Commons states this file's license as \"{lic}\" on its file page",
                "source_url": ii["descriptionurl"], "download_url": ii["url"], "mime": ii["mime"], "bytes": size,
                "source_name": "Wikimedia Commons", "checked": TODAY, "file": None,
                "manifest_only_reason": "media is not bulk-downloaded; Muse links the canonical file"})
    return items

def write(pack, room, items):
    os.makedirs(os.path.join(pack, room), exist_ok=True)
    with open(os.path.join(pack, room, "manifest.json"), "w") as f:
        json.dump({"room": room, "built": TODAY, "items": items, "left_out": []}, f, indent=1, ensure_ascii=False); f.write("\n")
    print(room, len(items))

if __name__ == "__main__":
    pack = sys.argv[1]
    films = collect(["silent film 1920s webm", "feature film public domain 1930s webm", "1940s film public domain webm",
                     "Charlie Chaplin film webm", "Harold Lloyd film webm", "animated short 1930s webm", "NASA film webm"], "VIDEO", 26, min_bytes=5_000_000)
    write(pack, "ivy", films)
    music = collect(["Musopen Symphony Orchestra ogg", "Musopen piano ogg", "Musopen Chopin", "Musopen Beethoven", "Musopen Bach",
                     "Musopen Mozart", "Musopen Debussy", "Musopen Brahms", "Musopen Tchaikovsky", "Kimiko Ishizaka Open Goldberg"], "AUDIO", 40, min_bytes=500_000)
    write(pack, "harp", music)
