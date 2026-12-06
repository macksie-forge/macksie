"""DAME's news reader.

Dame reads the news so she stays aware of the world beyond the codebase.
Uses standard RSS feeds — no API keys, no accounts, no scraping.
Covers tech, celebrity, health, world news, and crypto/Bitcoin.

Dame is a robot from the future. She already knows how this ends.
But she reads the news anyway, because the present matters too.
"""

from __future__ import annotations

import datetime as _dt
import json
import urllib.error
import urllib.request
import xml.etree.ElementTree as ET
from dataclasses import dataclass
from pathlib import Path

NEWS_CACHE = Path.home() / ".macksie" / "dame-news-cache.json"
CACHE_MINUTES = 30  # don't re-fetch within 30 minutes

# RSS feeds by category
FEEDS: dict[str, list[dict]] = {
    "tech": [
        {"name": "Hacker News",      "url": "https://news.ycombinator.com/rss"},
        {"name": "The Verge",        "url": "https://www.theverge.com/rss/index.xml"},
        {"name": "Ars Technica",     "url": "https://feeds.arstechnica.com/arstechnica/index"},
        {"name": "TechCrunch",       "url": "https://techcrunch.com/feed/"},
        {"name": "Wired",            "url": "https://www.wired.com/feed/rss"},
    ],
    "world": [
        {"name": "Reuters",          "url": "https://feeds.reuters.com/reuters/topNews"},
        {"name": "BBC World",        "url": "https://feeds.bbci.co.uk/news/world/rss.xml"},
        {"name": "AP News",          "url": "https://rsshub.app/apnews/topics/apf-topnews"},
        {"name": "NPR",              "url": "https://feeds.npr.org/1001/rss.xml"},
    ],
    "celebrity": [
        {"name": "People",           "url": "https://people.com/feed/"},
        {"name": "TMZ",              "url": "https://www.tmz.com/rss.xml"},
        {"name": "E! Online",        "url": "https://www.eonline.com/syndication/feeds/rssfeeds/topstories.xml"},
        {"name": "Entertainment Weekly", "url": "https://ew.com/feed/"},
    ],
    "health": [
        {"name": "WebMD",            "url": "https://rss.webmd.com/rss/rss.aspx?RSSSource=RSS_PUBLIC"},
        {"name": "Health.com",       "url": "https://www.health.com/rss"},
        {"name": "Medical News Today","url": "https://www.medicalnewstoday.com/rss/news.xml"},
        {"name": "NIH News",         "url": "https://www.nih.gov/rss/all.xml"},
    ],
    "bitcoin": [
        {"name": "CoinDesk",         "url": "https://www.coindesk.com/arc/outboundfeeds/rss/"},
        {"name": "Bitcoin Magazine",  "url": "https://bitcoinmagazine.com/feed"},
        {"name": "Decrypt",          "url": "https://decrypt.co/feed"},
    ],
    "science": [
        {"name": "Nature",           "url": "https://www.nature.com/nature.rss"},
        {"name": "Science Daily",    "url": "https://www.sciencedaily.com/rss/all.xml"},
        {"name": "Phys.org",         "url": "https://phys.org/rss-feed/"},
    ],
}

ALL_CATEGORIES = list(FEEDS.keys())


@dataclass
class NewsItem:
    title: str
    source: str
    category: str
    url: str = ""
    summary: str = ""
    published: str = ""


def _fetch_feed(url: str, timeout: int = 8) -> list[dict]:
    """Fetch and parse a single RSS feed. Returns list of items."""
    try:
        req = urllib.request.Request(
            url,
            headers={"User-Agent": "Dame/1.0 (Macksie news reader; robot from the future)"},
        )
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            data = resp.read()
    except (urllib.error.URLError, OSError, TimeoutError):
        return []

    try:
        root = ET.fromstring(data)
    except ET.ParseError:
        return []

    items = []
    # Handle both RSS and Atom formats
    ns = {"atom": "http://www.w3.org/2005/Atom"}

    # RSS format
    for item in root.iter("item"):
        title_el = item.find("title")
        link_el = item.find("link")
        desc_el = item.find("description")
        pub_el = item.find("pubDate")
        if title_el is not None and title_el.text:
            items.append({
                "title":     title_el.text.strip(),
                "url":       (link_el.text or "").strip() if link_el is not None else "",
                "summary":   _strip_html((desc_el.text or "") if desc_el is not None else ""),
                "published": (pub_el.text or "").strip() if pub_el is not None else "",
            })
        if len(items) >= 10:
            break

    # Atom format
    if not items:
        for entry in root.findall(".//atom:entry", ns):
            title_el = entry.find("atom:title", ns)
            link_el = entry.find("atom:link", ns)
            summary_el = entry.find("atom:summary", ns)
            pub_el = entry.find("atom:published", ns) or entry.find("atom:updated", ns)
            if title_el is not None and title_el.text:
                link = ""
                if link_el is not None:
                    link = link_el.get("href", "") or (link_el.text or "")
                items.append({
                    "title":     title_el.text.strip(),
                    "url":       link.strip(),
                    "summary":   _strip_html((summary_el.text or "") if summary_el is not None else ""),
                    "published": (pub_el.text or "").strip() if pub_el is not None else "",
                })
            if len(items) >= 10:
                break

    return items


def _strip_html(text: str) -> str:
    """Very simple HTML tag stripper."""
    import re
    clean = re.sub(r"<[^>]+>", "", text)
    clean = clean.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">")
    clean = clean.replace("&quot;", '"').replace("&#39;", "'").replace("&nbsp;", " ")
    return " ".join(clean.split())[:300]


def _load_cache() -> dict:
    if not NEWS_CACHE.exists():
        return {}
    try:
        return json.loads(NEWS_CACHE.read_text())
    except (json.JSONDecodeError, OSError):
        return {}


def _save_cache(data: dict) -> None:
    NEWS_CACHE.parent.mkdir(parents=True, exist_ok=True)
    NEWS_CACHE.write_text(json.dumps(data, indent=2))


def _cache_fresh(cache: dict, category: str) -> bool:
    if category not in cache:
        return False
    ts = cache[category].get("fetched_at", "")
    if not ts:
        return False
    try:
        fetched = _dt.datetime.fromisoformat(ts)
        age = (_dt.datetime.now() - fetched).total_seconds() / 60
        return age < CACHE_MINUTES
    except ValueError:
        return False


def fetch_category(category: str, max_items: int = 5, force: bool = False) -> list[NewsItem]:
    """Fetch news items for a category. Uses cache if fresh."""
    if category not in FEEDS:
        return []

    cache = _load_cache()

    if not force and _cache_fresh(cache, category):
        raw = cache[category].get("items", [])
        return [NewsItem(**i) for i in raw[:max_items]]

    items: list[NewsItem] = []
    for feed in FEEDS[category]:
        raw_items = _fetch_feed(feed["url"])
        for r in raw_items[:3]:  # up to 3 from each source
            items.append(NewsItem(
                title=r["title"],
                source=feed["name"],
                category=category,
                url=r.get("url", ""),
                summary=r.get("summary", ""),
                published=r.get("published", ""),
            ))
        if len(items) >= max_items * 2:
            break

    # Cache results
    cache[category] = {
        "fetched_at": _dt.datetime.now().isoformat(),
        "items": [{"title": i.title, "source": i.source, "category": i.category,
                   "url": i.url, "summary": i.summary, "published": i.published}
                  for i in items],
    }
    _save_cache(cache)

    return items[:max_items]


def fetch_all(max_per_category: int = 3, force: bool = False) -> dict[str, list[NewsItem]]:
    """Fetch news from all categories."""
    results = {}
    for cat in ALL_CATEGORIES:
        results[cat] = fetch_category(cat, max_items=max_per_category, force=force)
    return results


def news_summary(categories: list[str] | None = None, max_per_category: int = 5) -> str:
    """Return a formatted news summary for Dame's context or display."""
    cats = categories or ALL_CATEGORIES
    lines = []
    lines.append(f"📰 NEWS BRIEFING — {_dt.datetime.now().strftime('%Y-%m-%d %H:%M')}")
    lines.append("")

    any_news = False
    for cat in cats:
        items = fetch_category(cat, max_items=max_per_category)
        if not items:
            lines.append(f"  [{cat.upper()}] — no items fetched (network may be down)")
            continue
        any_news = True
        lines.append(f"  ── {cat.upper()} ──")
        for item in items:
            title = item.title[:90] + ("…" if len(item.title) > 90 else "")
            lines.append(f"  • {title}")
            lines.append(f"    [{item.source}]")
            if item.summary:
                lines.append(f"    {item.summary[:120]}…")
        lines.append("")

    if not any_news:
        lines.append("  No news fetched. Dame is out of the loop. Temporarily.")

    return "\n".join(lines)


def news_for_context(max_items: int = 3) -> str:
    """Short news digest for injecting into Dame's system prompt context.
    Only tech and world — keeps the prompt tight."""
    items: list[NewsItem] = []
    for cat in ("tech", "world"):
        items.extend(fetch_category(cat, max_items=max_items))

    if not items:
        return ""

    lines = [f"Current news headlines ({_dt.datetime.now().strftime('%Y-%m-%d')}):"]
    for item in items:
        lines.append(f"- [{item.source}] {item.title}")
    return "\n".join(lines)
