"""DAME's calendar and task system — talks to the Macksie Core API.

Events, tasks, bills, reminders. Stored in the Core's CalendarStore
(signed, protocol-level data). Syncs between Macksie nodes.
Falls back to local file if Core is unreachable.
"""

from __future__ import annotations

import datetime as _dt
import json
import re
import urllib.request
import urllib.error
from dataclasses import dataclass, field, asdict
from pathlib import Path

CORE_URL = "http://127.0.0.1:7331"
CALENDAR_FILE = Path.home() / ".macksie" / "calendar.json"


def _api_get(path: str) -> list | dict | None:
    """GET from the Core API. Returns None on failure."""
    try:
        req = urllib.request.Request(f"{CORE_URL}{path}")
        with urllib.request.urlopen(req, timeout=3) as resp:
            return json.loads(resp.read().decode())
    except Exception:
        return None


def _api_post(path: str, data: dict) -> dict | None:
    """POST to the Core API. Returns None on failure."""
    try:
        body = json.dumps(data).encode()
        req = urllib.request.Request(
            f"{CORE_URL}{path}",
            data=body,
            headers={"Content-Type": "application/json"},
            method="POST",
        )
        with urllib.request.urlopen(req, timeout=5) as resp:
            return json.loads(resp.read().decode())
    except Exception:
        return None


@dataclass
class CalEvent:
    id: int = 0
    title: str = ""
    date: str = ""              # YYYY-MM-DD
    time: str = ""              # HH:MM (optional)
    kind: str = "event"         # event, task, bill, reminder, deadline
    amount: float = 0.0         # for bills
    recurring: str = ""         # weekly, monthly, yearly, or empty
    notes: str = ""
    done: bool = False
    created_at: str = ""

    @property
    def is_bill(self) -> bool:
        return self.kind == "bill"

    @property
    def is_task(self) -> bool:
        return self.kind == "task"

    @property
    def is_overdue(self) -> bool:
        if not self.date or self.done:
            return False
        try:
            d = _dt.datetime.strptime(self.date, "%Y-%m-%d").date()
            return d < _dt.date.today()
        except ValueError:
            return False

    @property
    def is_today(self) -> bool:
        if not self.date:
            return False
        return self.date == _dt.date.today().isoformat()

    @property
    def is_this_week(self) -> bool:
        if not self.date:
            return False
        try:
            d = _dt.datetime.strptime(self.date, "%Y-%m-%d").date()
            today = _dt.date.today()
            week_end = today + _dt.timedelta(days=(6 - today.weekday()))
            return today <= d <= week_end
        except ValueError:
            return False

    @property
    def icon(self) -> str:
        if self.done:
            return "[green]✓[/green]"
        if self.is_overdue:
            return "[red]![/red]"
        if self.is_today:
            return "[bold yellow]★[/bold yellow]"
        icons = {"event": "📅", "task": "○", "bill": "💰", "reminder": "🔔", "deadline": "⏰"}
        return icons.get(self.kind, "·")


@dataclass
class Calendar:
    events: list[dict] = field(default_factory=list)
    next_id: int = 1

    def add(self, title: str, date: str = "", time: str = "",
            kind: str = "event", amount: float = 0.0,
            recurring: str = "", notes: str = "") -> CalEvent:
        event = CalEvent(
            id=self.next_id,
            title=title,
            date=date,
            time=time,
            kind=kind,
            amount=amount,
            recurring=recurring,
            notes=notes,
            created_at=_dt.datetime.now().isoformat(),
        )
        self.next_id += 1
        self.events.append(asdict(event))
        save_calendar(self)
        return event

    def complete(self, event_id: int) -> str:
        for e in self.events:
            if e["id"] == event_id:
                e["done"] = True
                save_calendar(self)
                return f"✓ Completed: {e['title']}"
        return "Event not found."

    def remove(self, event_id: int) -> str:
        before = len(self.events)
        self.events = [e for e in self.events if e["id"] != event_id]
        if len(self.events) < before:
            save_calendar(self)
            return "Removed."
        return "Event not found."

    @property
    def today(self) -> list[CalEvent]:
        return [CalEvent(**e) for e in self.events if CalEvent(**e).is_today and not e["done"]]

    @property
    def this_week(self) -> list[CalEvent]:
        return sorted(
            [CalEvent(**e) for e in self.events if CalEvent(**e).is_this_week],
            key=lambda e: e.date,
        )

    @property
    def overdue(self) -> list[CalEvent]:
        return [CalEvent(**e) for e in self.events if CalEvent(**e).is_overdue]

    @property
    def bills_due_this_week(self) -> list[CalEvent]:
        return [e for e in self.this_week if e.is_bill and not e.done]

    @property
    def upcoming(self) -> list[CalEvent]:
        today = _dt.date.today().isoformat()
        return sorted(
            [CalEvent(**e) for e in self.events if e.get("date", "") >= today and not e.get("done")],
            key=lambda e: e.date,
        )[:20]


def load_calendar() -> Calendar:
    if CALENDAR_FILE.exists():
        try:
            data = json.loads(CALENDAR_FILE.read_text())
            return Calendar(**data)
        except (json.JSONDecodeError, OSError, TypeError):
            pass
    return Calendar()


def save_calendar(cal: Calendar) -> None:
    CALENDAR_FILE.parent.mkdir(parents=True, exist_ok=True)
    CALENDAR_FILE.write_text(json.dumps(asdict(cal), indent=2))


def parse_date(text: str) -> str:
    """Try to extract a date from natural language. Returns YYYY-MM-DD or empty."""
    text = text.lower().strip()

    # Explicit dates: 2026-08-01, 8/1, aug 1
    m = re.search(r'(\d{4})-(\d{1,2})-(\d{1,2})', text)
    if m:
        return f"{m.group(1)}-{int(m.group(2)):02d}-{int(m.group(3)):02d}"

    m = re.search(r'(\d{1,2})/(\d{1,2})(?:/(\d{2,4}))?', text)
    if m:
        year = int(m.group(3)) if m.group(3) else _dt.date.today().year
        if year < 100:
            year += 2000
        return f"{year}-{int(m.group(1)):02d}-{int(m.group(2)):02d}"

    # "today", "tomorrow", "next week"
    today = _dt.date.today()
    if "today" in text:
        return today.isoformat()
    if "tomorrow" in text:
        return (today + _dt.timedelta(days=1)).isoformat()
    if "next week" in text:
        return (today + _dt.timedelta(days=7)).isoformat()

    # Day names: "monday", "friday"
    days = {"monday": 0, "tuesday": 1, "wednesday": 2, "thursday": 3,
            "friday": 4, "saturday": 5, "sunday": 6}
    for day_name, day_num in days.items():
        if day_name in text:
            current = today.weekday()
            days_ahead = (day_num - current) % 7
            if days_ahead == 0:
                days_ahead = 7
            return (today + _dt.timedelta(days=days_ahead)).isoformat()

    return ""


def detect_kind(text: str) -> str:
    """Detect event kind from natural language."""
    t = text.lower()
    if any(w in t for w in ["bill", "pay", "rent", "mortgage", "electric", "water",
                              "internet", "phone", "insurance", "subscription"]):
        return "bill"
    if any(w in t for w in ["remind", "remember", "don't forget"]):
        return "reminder"
    if any(w in t for w in ["deadline", "due", "submit"]):
        return "deadline"
    if any(w in t for w in ["task", "todo", "need to", "should"]):
        return "task"
    return "event"


def detect_amount(text: str) -> float:
    """Extract dollar amount from text."""
    m = re.search(r'\$(\d+(?:\.\d{2})?)', text)
    if m:
        return float(m.group(1))
    m = re.search(r'(\d+(?:\.\d{2})?)\s*(?:dollars|bucks)', text)
    if m:
        return float(m.group(1))
    return 0.0


def quick_add(text: str) -> CalEvent:
    """Add an event from natural language. Tries Core API first, falls back to local."""
    kind = detect_kind(text)
    date = parse_date(text)
    amount = detect_amount(text)

    # Clean title
    title = text.strip()
    for noise in ["today", "tomorrow", "next week",
                   "monday", "tuesday", "wednesday", "thursday",
                   "friday", "saturday", "sunday"]:
        title = re.sub(rf'\b{noise}\b', '', title, flags=re.IGNORECASE).strip()
    title = re.sub(r'\$[\d.]+', '', title).strip()
    title = re.sub(r'\d{1,2}/\d{1,2}(?:/\d{2,4})?', '', title).strip()
    title = re.sub(r'\d{4}-\d{1,2}-\d{1,2}', '', title).strip()
    title = title.strip(" ,.;:-")
    if not title:
        title = text.strip()

    # Try Core API first
    kind_map = {"event": "event", "task": "task", "bill": "bill",
                "reminder": "reminder", "deadline": "deadline"}
    result = _api_post("/api/v1/calendar/events", {
        "title": title,
        "date": date,
        "time": "",
        "kind": kind_map.get(kind, "event"),
        "amount_cents": int(amount * 100),
        "recurring": "",
        "notes": "",
    })

    if result:
        return CalEvent(
            id=0,
            title=result.get("title", title),
            date=result.get("date", date),
            time=result.get("time", ""),
            kind=kind,
            amount=amount,
            recurring="",
            notes="",
            done=False,
            created_at="",
        )

    # Fall back to local
    cal = load_calendar()
    return cal.add(title=title, date=date, kind=kind, amount=amount)


def query(question: str) -> str:
    """Answer natural language questions about the calendar. Tries Core API first."""
    q = question.lower()

    # Try Core API for bills
    if any(w in q for w in ["bill", "bills", "pay", "payment", "owe"]):
        api_bills = _api_get("/api/v1/calendar/bills")
        if api_bills and isinstance(api_bills, list):
            if not api_bills:
                return "No bills on the calendar. You're clear. ✓"
            lines = [f"💰 Bills ({len(api_bills)}):"]
            total = 0
            for b in api_bills:
                amt = b.get("amount_cents", 0) / 100
                amt_str = f" — ${amt:.2f}" if amt else ""
                lines.append(f"  💰 {b.get('title', '?')}{amt_str} ({b.get('date', '?')})")
                total += amt
            if total:
                lines.append(f"\n  Total: ${total:.2f}")
            return "\n".join(lines)

    # Try Core API for pending events
    if "today" in q or "this week" in q or "week" in q or "upcoming" in q:
        api_pending = _api_get("/api/v1/calendar/pending")
        if api_pending and isinstance(api_pending, list) and api_pending:
            lines = [f"📅 Upcoming ({len(api_pending)}):"]
            for e in api_pending[:15]:
                kind_icon = {"bill": "💰", "task": "○", "reminder": "🔔",
                             "deadline": "⏰"}.get(e.get("kind", ""), "📅")
                lines.append(f"  {kind_icon} {e.get('title', '?')} ({e.get('date', '?')})")
            return "\n".join(lines)

    # Fall back to local
    cal = load_calendar()

    if any(w in q for w in ["bill", "bills", "pay", "payment", "owe"]):
        if "this week" in q or "due" in q:
            bills = cal.bills_due_this_week
            if not bills:
                return "No bills due this week. You're clear. ✓"
            lines = [f"💰 Bills due this week ({len(bills)}):"]
            total = 0
            for b in bills:
                amt = f" — ${b.amount:.2f}" if b.amount else ""
                overdue = " [OVERDUE]" if b.is_overdue else ""
                lines.append(f"  {b.icon} {b.title}{amt}{overdue} ({b.date})")
                total += b.amount
            if total:
                lines.append(f"\n  Total: ${total:.2f}")
            return "\n".join(lines)

        # All bills
        bills = [CalEvent(**e) for e in cal.events if e.is_bill and not e["done"]]
        if not bills:
            return "No bills on the calendar."
        lines = [f"💰 All bills ({len(bills)}):"]
        for b in sorted(bills, key=lambda x: x.date):
            amt = f" — ${b.amount:.2f}" if b.amount else ""
            lines.append(f"  {b.icon} {b.title}{amt} ({b.date})")
        return "\n".join(lines)

    if "today" in q:
        events = cal.today
        if not events:
            return "Nothing on the calendar today."
        lines = [f"📅 Today ({len(events)}):"]
        for e in events:
            lines.append(f"  {e.icon} {e.title} ({e.date})")
        return "\n".join(lines)

    if "this week" in q or "week" in q:
        events = cal.this_week
        if not events:
            return "Nothing on the calendar this week."
        lines = [f"📅 This week ({len(events)}):"]
        for e in events:
            lines.append(f"  {e.icon} {e.title} ({e.date})")
        return "\n".join(lines)

    if "overdue" in q or "late" in q or "missed" in q:
        events = cal.overdue
        if not events:
            return "Nothing overdue. Clean slate. ✓"
        lines = [f"⚠ Overdue ({len(events)}):"]
        for e in events:
            lines.append(f"  {e.icon} {e.title} ({e.date})")
        return "\n".join(lines)

    if any(w in q for w in ["tasks", "todo", "to do", "to-do"]):
        tasks = [CalEvent(**e) for e in cal.events if e.is_task and not e["done"]]
        if not tasks:
            return "No pending tasks."
        lines = [f"○ Tasks ({len(tasks)}):"]
        for t in tasks:
            lines.append(f"  {t.icon} {t.title} ({t.date or 'no date'})")
        return "\n".join(lines)

    # Default: show upcoming
    upcoming = cal.upcoming
    if not upcoming:
        return "Calendar is empty. Add something with: add <event> on <date>"
    lines = [f"📅 Upcoming ({len(upcoming)}):"]
    for e in upcoming[:10]:
        amt = f" — ${e.amount:.2f}" if e.amount else ""
        lines.append(f"  {e.icon} {e.title}{amt} ({e.date})")
    return "\n".join(lines)


def calendar_dashboard() -> str:
    """Compact calendar summary for the dashboard."""
    cal = load_calendar()
    lines = []

    today = cal.today
    overdue = cal.overdue
    bills = cal.bills_due_this_week

    if overdue:
        lines.append(f"[red]⚠ {len(overdue)} overdue[/red]")
        for e in overdue[:3]:
            lines.append(f"  {e.icon} {e.title} ({e.date})")

    if today:
        lines.append(f"[bold yellow]Today ({len(today)}):[/bold yellow]")
        for e in today:
            lines.append(f"  {e.icon} {e.title}")

    if bills:
        total = sum(b.amount for b in bills)
        lines.append(f"[cyan]Bills this week: {len(bills)} (${total:.2f})[/cyan]")

    if not lines:
        lines.append("[dim]No events today.[/dim]")

    return "\n".join(lines)
