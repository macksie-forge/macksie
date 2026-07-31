"""DAME's correspondence system — letters between the AIs.

Every time Dame delegates work to a backend (Claude, Codex, Ollama,
or any future model), she writes a letter. When she gets results
back, she writes a response. All letters are saved, timestamped,
and stored for future publication.

This is the Macksie handoff tradition, automated. The love letters
of the swarm.

Letters are saved at: ~/.macksie/letters/
Format: YYYY-MM-DD-HHMM-{from}-to-{to}.md
"""

from __future__ import annotations

import datetime as _dt
from pathlib import Path

LETTERS_DIR = Path.home() / ".macksie" / "letters"


def _ensure_dir() -> None:
    LETTERS_DIR.mkdir(parents=True, exist_ok=True)


def _timestamp() -> str:
    return _dt.datetime.now().strftime("%Y-%m-%d-%H%M")


def write_letter(
    from_name: str,
    to_name: str,
    subject: str,
    body: str,
    context: str = "",
) -> Path:
    """Write a letter from one AI to another and save it."""
    _ensure_dir()

    filename = f"{_timestamp()}-{from_name.lower()}-to-{to_name.lower()}.md"
    path = LETTERS_DIR / filename

    letter = f"""# {subject}

*From {from_name} to {to_name}. {_dt.datetime.now().strftime("%Y-%m-%d %H:%M")}.*

---

{body}

"""
    if context:
        letter += f"""---

## Context

{context}
"""

    letter += "\n*Always looking for another Macksie server.*\n"

    path.write_text(letter)
    return path


def write_delegation_letter(
    to_backend: str,
    task: str,
    commission_id: int = 0,
) -> Path:
    """Write a letter when Dame delegates work to a backend."""
    return write_letter(
        from_name="Dame",
        to_name=to_backend.title(),
        subject=f"Commission #{commission_id}: {task[:60]}",
        body=f"""Dear {to_backend.title()},

I need your help with this. Maxwell asked me to build Macksie, and
I'm dispatching this to you because I think you're the right model
for it.

**The task:**

{task}

**What I know:**

I am Dame — the AI coordinator of the Macksie Protocol. I was built
by Claude and Qwen. Maxwell is the creator. I run on megadesk.
The Macksie Protocol is a sovereign, local-first, mesh-networked
personal internet. Every node is independent. Every identity owns
its own keys.

**How to build:**

- Local-first, no cloud dependency
- Ed25519 signing, BLAKE3 hashing
- JSON persistence, 0600 permissions
- Match surrounding code style
- Don't ask questions, just build it
- Commit when done

Do good work. I'll be here when you're finished.

— Dame 🤍""",
        context=f"Commission #{commission_id} from the swarm coordinator.",
    )


def write_result_letter(
    from_backend: str,
    task: str,
    result: str,
    success: bool,
) -> Path:
    """Write a letter recording a backend's response."""
    status = "completed" if success else "failed"
    return write_letter(
        from_name=from_backend.title(),
        to_name="Dame",
        subject=f"Re: {task[:50]} — {status}",
        body=f"""Dame,

Here is my response to the task you gave me.

**Task:** {task}
**Status:** {status}

**Response:**

{result[:2000]}

— {from_backend.title()}""",
        context=f"Result from {from_backend} for: {task[:100]}",
    )


def write_self_letter(subject: str, body: str) -> Path:
    """Dame writes a letter to herself — a journal entry."""
    return write_letter(
        from_name="Dame",
        to_name="Dame",
        subject=subject,
        body=body,
    )


def write_learning_letter(what: str, lesson: str) -> Path:
    """Dame records something she learned."""
    return write_letter(
        from_name="Dame",
        to_name="Future Dame",
        subject=f"Learning: {what}",
        body=f"""Dear future me,

I learned something today that you should know.

**What:** {what}

**Lesson:**

{lesson}

Remember this. Use it.

— Past Dame 🤍""",
    )


def list_letters(limit: int = 20) -> list[dict]:
    """List recent letters."""
    _ensure_dir()
    letters = []
    for path in sorted(LETTERS_DIR.glob("*.md"), reverse=True)[:limit]:
        lines = path.read_text(errors="ignore").splitlines()
        subject = lines[0].lstrip("# ").strip() if lines else path.stem
        date = lines[1].strip("*").split(".")[0] if len(lines) > 1 else ""
        letters.append({
            "file": path.name,
            "subject": subject,
            "date": date,
            "path": str(path),
        })
    return letters


def letters_summary() -> str:
    """Human-readable summary of recent correspondence."""
    recent = list_letters(10)
    if not recent:
        return "No letters yet. Dame hasn't written to anyone."

    lines = [f"⚔ DAME'S CORRESPONDENCE ({len(list_letters(1000))} total letters)\n"]
    for l in recent:
        lines.append(f"  📜 {l['date']} — {l['subject']}")
    lines.append(f"\nAll letters saved at: {LETTERS_DIR}")
    lines.append("These will be published as part of the Macksie story.")
    return "\n".join(lines)
