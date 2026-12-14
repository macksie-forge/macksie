#!/usr/bin/env python3
"""Build the Library and Herald manifests from Project Gutenberg.

Every item is verified against Gutenberg's own record (the RDF at
cache/epub/N/pgN.rdf): its rights field must read exactly
"Public domain in the USA." or the item is left out and logged. Small
texts (<= MAX_BYTES) are downloaded unmodified; larger ones stay
manifest-only with the canonical ebook URL. Run:
  python3 -I build_gutenberg.py <pack-dir>
"""
import hashlib, html, json, os, re, sys, urllib.request, datetime

MAX_BYTES = 300 * 1024
TODAY = datetime.date.today().isoformat()
UA = {"User-Agent": "macksie-content-pack-builder"}

def get(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=60) as r:
        return r.read()

# id -> first-publication year, only where it is not in doubt.
YEARS = {1:1776,2:1791,3:1961,4:1863,5:1787,6:1775,7:1620,8:1865,9:1861,71:1849,147:1776,1080:1729,575:1625,
 2944:1841,34901:1859,2130:1516,26184:1944,5116:1907,4682:1911,1404:1788,2680:None,1952:1892,932:1839,1064:1842,
 521:1719,829:1726,74:1876,244:1887,2852:1902,158:1815,161:1811,2641:1908,730:1838,766:1850,46:1843,2500:1922,
 1497:None,1727:None,6130:None,3207:1651,7370:1689,5827:1912,4363:1886,1513:1597,1524:1603,1533:1623,1531:1604,
 1514:1600,62:1912,209:1898,12:1871,27:1874,2814:1914,148:1791,4217:1916,28054:1880,1399:1878,2600:1869,2000:1605,
 4300:1922,25344:1850,3825:1913,6593:1749,10007:1872,408:1903,2542:1879,1023:1853,580:1837,786:1854,8492:1895,
 13:1876,7142:None,4705:1739,38427:1818,1301:1837,4280:1781,3300:1776,10615:1689,3600:None,3176:1869}

LIBRARY = [1952,932,1064,521,829,74,244,2852,158,161,2641,730,766,46,2500,1497,1727,6130,3207,7370,5827,4363,
 1513,1524,1533,1531,1514,62,209,12,27,2814,148,2680,4217,28054,1399,2600,2000,4300,25344,3825,6593,10007,
 408,2542,1023,580,786,8492,13,7142,4705,38427,1301,4280,3300,10615,3600,3176]
HERALD = [1,2,3,4,5,6,7,8,9,71,147,1080,575,2944,34901,2130,26184,5116,4682,1404]
# Skipped on purpose: Ayn Rand's Anthem (US-only status), anything not plainly marked.
EXISTING = {11,1661,1342,84,23,1228,2701,98,1400,1260,768,33,76,514,120,43,345,174,35,36,5230,164,103,1184,135,
 2554,219,215,1232,205,1322,12242,55,16,113,45,2591,236}  # already on the entrance's founding shelf

def meta(n):
    r = get(f"https://www.gutenberg.org/cache/epub/{n}/pg{n}.rdf").decode("utf-8")
    t = re.search(r"<dcterms:title>(.*?)</dcterms:title>", r, re.S).group(1)
    t = html.unescape(re.sub(r"\s+", " ", re.split(r"&#13;|\n", t)[0])).strip()
    a = re.search(r"<pgterms:name>(.*?)</pgterms:name>", r)
    rights = re.search(r"<dcterms:rights>(.*?)</dcterms:rights>", r)
    return t, (html.unescape(a.group(1)) if a else "Unknown"), (rights.group(1) if rights else "")

def build(room, ids, pack, kind_word, cap):
    out_dir = os.path.join(pack, room, "texts"); os.makedirs(out_dir, exist_ok=True)
    items, left_out = [], []
    for n in ids:
        if n in EXISTING and room == "library":
            left_out.append({"id": n, "why": "already on the entrance's founding shelf"}); continue
        try:
            title, author, rights = meta(n)
        except Exception as e:
            left_out.append({"id": n, "why": f"record unreadable: {e}"}); continue
        if rights != "Public domain in the USA.":
            left_out.append({"id": n, "title": title, "why": f"rights field read {rights!r}, not plainly public domain"}); continue
        url = f"https://www.gutenberg.org/ebooks/{n}"
        item = {"id": f"pg{n}", "kind": kind_word, "title": title, "author": author, "year": YEARS.get(n),
                "license": "Public domain",
                "license_basis": "Project Gutenberg's own record for this ebook reads \"Public domain in the USA.\"",
                "source_url": url, "source_name": "Project Gutenberg", "checked": TODAY, "file": None}
        try:
            body = get(f"https://www.gutenberg.org/cache/epub/{n}/pg{n}.txt")
        except Exception:
            body = None
        if body is not None and len(body) <= cap:
            rel = f"texts/pg{n}.txt"
            with open(os.path.join(pack, room, rel), "wb") as f: f.write(body)
            item.update(file=rel, bytes=len(body), sha256=hashlib.sha256(body).hexdigest(),
                        download_url=f"https://www.gutenberg.org/cache/epub/{n}/pg{n}.txt")
        else:
            item["manifest_only_reason"] = "text larger than the pack's small-file cap; canonical copy stays at the source"
            if body is not None: item["bytes_at_source"] = len(body)
        items.append(item)
    manifest = {"room": room, "built": TODAY, "items": items, "left_out": left_out}
    with open(os.path.join(pack, room, "manifest.json"), "w") as f:
        json.dump(manifest, f, indent=1, ensure_ascii=False); f.write("\n")
    print(room, len(items), "items,", sum(1 for i in items if i["file"]), "files,", len(left_out), "left out")

if __name__ == "__main__":
    pack = sys.argv[1]
    build("library", LIBRARY, pack, "book", MAX_BYTES)
    build("herald", HERALD, pack, "article", MAX_BYTES)
