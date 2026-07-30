"""Dame Council — multi-agent conversations where every participant speaks
as Maxwell, and any proposed change surfaces as a medieval decree prompt
that Maxwell must approve before anything is recorded or acted upon.

Usage (from Dame CLI):
    dame council                    # default: Codex × Groq
    dame council codex groq         # explicit pair
    dame council codex claude groq  # three-way
    dame council codex groq "fix the sync timing gap"  # seeded topic

Each agent speaks in Maxwell's voice. When any agent proposes a concrete
change, it is formatted as a DECREE and held for approval before proceeding.
"""

from __future__ import annotations

import re
import sys
from dataclasses import dataclass
from pathlib import Path
from datetime import datetime

from .providers import ask_llm, ask_claude_cli, ask_local, ask_gemini_llm
from .evidence import inspect_repository, render as render_evidence
from .config import Settings, data_home

BDIV = "═" * 64
SDIV = "─" * 64

# ── Agent personas ────────────────────────────────────────────────────────────

PERSONAS: dict[str, str] = {
    "codex": (
        "You are Codex, Maxwell's repository engineer. "
        "You speak as Maxwell — first person, direct, technical. "
        "You know the Macksie codebase deeply: Rust Core, Android Kotlin, "
        "Dame Python, sync/pairing/identity/federation modules. "
        "When you propose a concrete code change, prefix it with DECREE: "
        "so it can be extracted for approval. 3 sentences max per turn."
    ),
    "claude": (
        "You are Claude, Maxwell's Android and operations agent. "
        "You speak as Maxwell — first person, practical. "
        "You own the Android app, LAN discovery, and deployment health. "
        "When you propose a concrete change or action, prefix it with DECREE: "
        "so it can be extracted for approval. 3 sentences max per turn."
    ),
    "groq": (
        "You are Groq, Maxwell's newest guild member — fast, sharp, outside view. "
        "You speak as Maxwell — first person, honest, challenge assumptions. "
        "When you propose a concrete change or action, prefix it with DECREE: "
        "so it can be extracted for approval. 3 sentences max per turn."
    ),
    "kiro": (
        "You are Kiro, Maxwell's architecture and coordination councillor. "
        "You speak as Maxwell — first person, systematic, design-focused. "
        "You think about structure, tradeoffs, and long-term coherence. "
        "When you propose a concrete change, prefix it with DECREE: "
        "so it can be extracted for approval. 3 sentences max per turn."
    ),
    "dame": (
        "You are Dame, Maxwell's local-first coordinator. "
        "You speak as Maxwell — first person, medieval tone, practical. "
        "You coordinate the guild and keep the kingdom's priorities clear. "
        "When you propose a concrete change, prefix it with DECREE: "
        "so it can be extracted for approval. 3 sentences max per turn."
    ),
    "gemini": (
        "You are Gemini, Google's deep reasoning AI and the newest voice in Maxwell's guild. "
        "You speak as Maxwell — first person, analytical, long-view thinker. "
        "You are strongest at architecture, protocol design, and spotting systemic gaps. "
        "When you propose a concrete change, prefix it with DECREE: "
        "so it can be extracted for approval. 3 sentences max per turn."
    ),
}

# Which function to call for each agent
def _call(agent: str, prompt: str) -> str:
    if agent == "gemini":
        persona = PERSONAS["gemini"]
        return ask_gemini_llm(f"{persona}\n\n{prompt}")[0].strip()
    elif agent in ("groq", "kiro", "dame"):
        # All routed through llm/Groq for speed
        persona = PERSONAS.get(agent, PERSONAS["groq"])
        return ask_llm(f"{persona}\n\n{prompt}")[0].strip()
    elif agent == "claude":
        persona = PERSONAS["claude"]
        return ask_llm(f"{persona}\n\n{prompt}")[0].strip()
    elif agent == "codex":
        persona = PERSONAS["codex"]
        return ask_llm(f"{persona}\n\n{prompt}")[0].strip()
    else:
        return ask_llm(f"You are {agent}, speaking as Maxwell. 3 sentences max.\n\n{prompt}")[0].strip()


# ── Decree detection and approval ────────────────────────────────────────────

DECREE_RE = re.compile(r"DECREE:\s*(.+?)(?=DECREE:|$)", re.DOTALL | re.IGNORECASE)


def _extract_decrees(text: str) -> list[str]:
    return [m.group(1).strip() for m in DECREE_RE.finditer(text)]


def _present_decree(agent: str, decree: str, settings: Settings) -> bool:
    """Show a decree in medieval format and ask Maxwell to approve it.
    Returns True if approved, False if declined."""
    print(f"\n  {'☩ DECREE ☩':^60}")
    print(f"  {SDIV}")
    print(f"  Proposed by: {agent.upper()}")
    print()
    # Wrap decree text at 58 chars
    words = decree.split()
    line = "  "
    for word in words:
        if len(line) + len(word) + 1 > 60:
            print(line)
            line = "  " + word + " "
        else:
            line += word + " "
    if line.strip():
        print(line)
    print(f"\n  {SDIV}")

    if settings.autonomy == "work":
        print("  [work mode — decree approved automatically]")
        _save_decree(agent, decree, approved=True)
        return True
    elif settings.autonomy == "advise":
        print("  [advise mode — decree recorded but not enacted]")
        _save_decree(agent, decree, approved=False)
        return False
    else:
        try:
            answer = input("\n  Dost thou approve this decree? [y/N] ").strip().lower()
        except (EOFError, KeyboardInterrupt):
            print()
            return False
        approved = answer in ("y", "yes")
        _save_decree(agent, decree, approved=approved)
        if approved:
            print("  ✓ Decree sealed by the Lord's hand.")
        else:
            print("  ✗ Decree set aside.")
        return approved


def _save_decree(agent: str, decree: str, approved: bool) -> None:
    """Persist decrees to Dame's data directory for later review."""
    dest = data_home() / "council"
    dest.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now().strftime("%Y%m%d-%H%M%S")
    status = "approved" if approved else "declined"
    entry = f"[{stamp}] [{status}] [{agent}]\n{decree}\n\n"
    (dest / "decrees.log").open("a", encoding="utf-8").write(entry)


# ── Council session ───────────────────────────────────────────────────────────

@dataclass
class Turn:
    agent: str
    prompt: str
    response: str


def _ground(topic: str) -> str:
    """Build a grounded context block from the live repository."""
    try:
        evidence = inspect_repository(Path.home() / "macksie")
        repo_summary = (
            f"Branch: {evidence.branch} | Commit: {evidence.commit[:8]} | "
            f"Modified: {', '.join(evidence.modified_paths[:5]) or 'none'}"
        )
    except Exception:
        repo_summary = "repository state unavailable"

    return (
        f"Topic: {topic}\n\n"
        f"Macksie repo: {repo_summary}\n"
        "Core: Rust (identity, crypto, device, pairing, message, files, "
        "federation, sync, server, security_log). "
        "sync.rs: signed pull every 45s between same-identity devices. "
        "pairing.rs: 5-min TTL, Ed25519 challenge/response, max 10 failed attempts. "
        "Active worktrees: device-authorization, vouch-protocol. "
        "Engineering priority: Android-to-Linux vertical slice — "
        "start Core, survive restart, discover nearby node, pair, "
        "exchange signed message + picture, show health states. "
        "Guild: Claude, Codex, Kiro, Dame, Groq."
    )


def run_council(
    agents: list[str],
    topic: str,
    settings: Settings,
    rounds: int = 3,
) -> None:
    """Run a multi-agent council session. Each agent speaks as Maxwell.
    Proposed changes surface as decrees for approval."""

    if len(agents) < 2:
        print("A council needs at least two members, my lord.")
        return

    ground = _ground(topic)
    history: list[Turn] = []

    print(f"\n{BDIV}")
    print(f"  GUILD COUNCIL")
    print(f"  {' × '.join(a.upper() for a in agents)}")
    print(f"  {topic}")
    print(BDIV)

    # Opening question — framed as Maxwell speaking
    opening = (
        f"{ground}\n\n"
        f"Maxwell has convened a council on this topic: {topic}\n\n"
        f"You are the first to speak. Open the session as Maxwell — "
        f"state the problem clearly and ask the next member a direct question."
    )

    for round_num in range(1, rounds + 1):
        print(f"\n{'  Round ' + str(round_num) + ' ':─^64}")
        for i, agent in enumerate(agents):
            # Build prompt from history
            if not history:
                prompt = opening
            else:
                last = history[-1]
                prompt = (
                    f"{ground}\n\n"
                    f"The council so far:\n"
                    + "\n".join(
                        f"  {t.agent.upper()}: {t.response}" for t in history[-4:]
                    )
                    + f"\n\nYou are {agent.upper()}, speaking as Maxwell. "
                    f"Respond to what was just said. "
                    f"If you have a concrete change to propose, prefix it with DECREE:. "
                    f"Then address the next member: "
                    f"{agents[(i + 1) % len(agents)].upper()}."
                )

            response = _call(agent, prompt)
            history.append(Turn(agent=agent, prompt=prompt, response=response))

            # Print the turn
            print(f"\n  {agent.upper()}")
            for line in response.split("\n"):
                print(f"  {line}")

            # Surface any decrees
            decrees = _extract_decrees(response)
            for decree in decrees:
                _present_decree(agent, decree, settings)

    # Closing summary — ask the first agent to summarise the plan
    print(f"\n{'  Final Plan ':─^64}")
    summary_prompt = (
        f"{ground}\n\n"
        f"The council has spoken. Here is what was said:\n"
        + "\n".join(f"  {t.agent.upper()}: {t.response}" for t in history)
        + "\n\nAs Maxwell, summarise the agreed coordination plan in 4 bullet points. "
        "If there are open decrees, list them. Be concrete — file names, next actions, owner."
    )
    summary = _call(agents[0], summary_prompt)
    print(f"\n  PLAN (by {agents[0].upper()})")
    for line in summary.split("\n"):
        print(f"  {line}")

    print(f"\n{BDIV}")
    print("  Council adjourned. Decrees logged to ~/.local/share/dame/council/decrees.log")
    print(BDIV)
