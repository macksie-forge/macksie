"""Dame Council — multi-agent conversations where every participant speaks
as Maxwell, and any proposed change surfaces as a medieval decree prompt
that Maxwell must approve before anything is recorded or acted upon.

Usage (from Dame CLI):
    dame council                    # default: Dame × Groq × Gemini × Claude
    dame council codex groq         # explicit pair
    dame council codex claude groq  # three-way
    dame council codex groq "fix the sync timing gap"  # seeded topic

Each agent speaks in Maxwell's voice. When any agent proposes a concrete
change, it is formatted as a DECREE and held for approval before proceeding.
"""

from __future__ import annotations

import os
import re
import sys
import time
from concurrent.futures import FIRST_COMPLETED, ThreadPoolExecutor, wait
from dataclasses import dataclass
from pathlib import Path
from datetime import datetime
from typing import Callable

from .providers import (
    ask_claude_cli,
    ask_codex_read_only,
    cancel_active_provider_processes,
    ask_gemini_llm,
    ask_groq,
    ask_kiro_cli,
    ask_local,
)
from .health import STATUS_LABELS, check_all

# Short deadline for the pre-flight ping — this only needs to catch a
# provider that's flatly out of quota or missing, not stand in for the
# full council round's own (longer) per-turn timeout.
PREFLIGHT_TIMEOUT_SECONDS = 15
from .evidence import inspect_repository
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

# Which actual provider/model to call for each council member.
def _call(agent: str, prompt: str, *, timeout: int) -> str:
    if agent == "gemini":
        persona = PERSONAS["gemini"]
        return ask_gemini_llm(
            f"{persona}\n\n{prompt}", timeout=timeout
        )[0].strip()
    elif agent == "groq":
        persona = PERSONAS["groq"]
        return ask_groq(f"{persona}\n\n{prompt}", timeout=timeout)[0].strip()
    elif agent == "kiro":
        persona = PERSONAS["kiro"]
        return ask_kiro_cli(
            f"{persona}\n\n{prompt}", allow_tools=False, timeout=timeout
        )[0].strip()
    elif agent == "dame":
        persona = PERSONAS["dame"]
        return ask_local(
            f"{persona}\n\n{prompt}", mode="local", timeout=timeout
        )[0].strip()
    elif agent == "claude":
        persona = PERSONAS["claude"]
        return ask_claude_cli(
            f"{persona}\n\n{prompt}", timeout=timeout
        )[0].strip()
    elif agent == "codex":
        persona = PERSONAS["codex"]
        return ask_codex_read_only(
            f"{persona}\n\n{prompt}", timeout=timeout
        )[0].strip()
    else:
        return f"{agent} is not a configured council provider."


def _failed(response: str) -> bool:
    lowered = response.lower()
    return not response.strip() or any(
        marker in lowered
        for marker in (
            "request failed:",
            "timed out after",
            "not installed or not on path",
            "having trouble responding",
        )
    )


def _parallel_turn(
    agents: list[str],
    prompts: dict[str, str],
    *,
    timeout: int,
    on_progress: Callable[[dict[str, str], float, int], None] | None = None,
) -> dict[str, str]:
    """Run one independent turn per provider concurrently.

    Each provider has the same short deadline. CLI process groups are stopped
    by the provider layer on timeout, so a disconnected service cannot leave
    a hidden coding agent running in the background.
    """

    responses: dict[str, str] = {}
    executor = ThreadPoolExecutor(max_workers=len(agents))
    futures = {
        executor.submit(_call, agent, prompts[agent], timeout=timeout): agent
        for agent in agents
    }
    statuses = {agent: "THINKING" for agent in agents}
    pending = set(futures)
    started = time.monotonic()
    deadline = started + timeout + 3
    try:
        if on_progress:
            on_progress(statuses.copy(), 0.0, timeout)
        while pending and time.monotonic() < deadline:
            done, pending = wait(
                pending,
                timeout=min(1.0, max(0.0, deadline - time.monotonic())),
                return_when=FIRST_COMPLETED,
            )
            for future in done:
                agent = futures[future]
                try:
                    responses[agent] = future.result()
                except Exception as error:
                    responses[agent] = f"{agent} request failed: {error}"
                statuses[agent] = "ERROR" if _failed(responses[agent]) else "DONE"
            if on_progress:
                on_progress(statuses.copy(), time.monotonic() - started, timeout)
    finally:
        for future in pending:
            agent = futures[future]
            if not future.done():
                future.cancel()
                responses[agent] = f"{agent} request failed: council deadline reached"
                statuses[agent] = "TIMEOUT"
        if pending:
            cancel_active_provider_processes()
        if on_progress:
            on_progress(statuses.copy(), time.monotonic() - started, timeout)
        executor.shutdown(wait=False, cancel_futures=True)
    return responses


def _progress_lines(
    agents: list[str],
    statuses: dict[str, str],
    elapsed: float,
    timeout: int,
) -> list[str]:
    """Render honest time-budget bars; model completion percentage is unknowable."""

    width = 20
    used = min(1.0, elapsed / timeout)
    filled = min(width, int(width * used))
    bar = "█" * filled + "░" * (width - filled)
    lines = [
        f"  Council heartbeat: {elapsed:5.1f}s elapsed / {timeout}s deadline"
    ]
    for agent in agents:
        status = statuses.get(agent, "WAITING")
        marker = {
            "THINKING": "●",
            "DONE": "✓",
            "ERROR": "!",
            "TIMEOUT": "×",
        }.get(status, "·")
        display_bar = "█" * width if status == "DONE" else bar
        lines.append(
            f"  {marker} {agent.upper():8} [{display_bar}] {status}"
        )
    lines.append("  Ctrl+C cancels every active CLI provider.")
    return lines


class _ProgressDisplay:
    """Update one terminal status block without flooding redirected logs."""

    def __init__(self, agents: list[str]) -> None:
        self.agents = agents
        self.lines = 0
        self.last_log_second = -1
        self.tty = sys.stdout.isatty()

    def update(
        self, statuses: dict[str, str], elapsed: float, timeout: int
    ) -> None:
        lines = _progress_lines(self.agents, statuses, elapsed, timeout)
        if self.tty:
            if self.lines:
                sys.stdout.write(f"\033[{self.lines}F")
            for line in lines:
                sys.stdout.write(f"\033[2K{line}\n")
            sys.stdout.flush()
            self.lines = len(lines)
            return

        second = int(elapsed)
        finished = all(status != "THINKING" for status in statuses.values())
        if second == self.last_log_second and not finished:
            return
        self.last_log_second = second
        summary = ", ".join(
            f"{agent}={statuses.get(agent, 'WAITING').lower()}"
            for agent in self.agents
        )
        print(f"  [{elapsed:4.1f}s/{timeout}s] {summary}", flush=True)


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


def excuse_unreachable_agents(agents: list[str]) -> list[str]:
    """Ping every online agent before convening so a round isn't wasted
    waiting out a full turn timeout on a member who's out of quota or
    missing this session. "dame" is the local model and isn't probed —
    it has no quota to run out of.
    """
    probeable = tuple(agent for agent in agents if agent != "dame" and agent in {
        "claude", "codex", "groq", "gemini", "kiro",
    })
    if not probeable:
        return agents

    print(f"Dame is pinging {len(probeable)} councillor(s) before convening...")
    results = {
        result.name: result
        for result in check_all(probeable, timeout=PREFLIGHT_TIMEOUT_SECONDS)
    }
    survivors: list[str] = []
    for agent in agents:
        result = results.get(agent)
        if result is None or result.status == "ok":
            survivors.append(agent)
        else:
            label = STATUS_LABELS.get(result.status, result.status.upper())
            print(f"  excusing {agent.upper()} from this council — {label}")
    return survivors


def run_council(
    agents: list[str],
    topic: str,
    settings: Settings,
    rounds: int = 1,
) -> None:
    """Run a multi-agent council session. Each agent speaks as Maxwell.
    Proposed changes surface as decrees for approval."""

    if len(agents) < 2:
        print("A council needs at least two members, my lord.")
        return

    agents = excuse_unreachable_agents(agents)
    if len(agents) < 2:
        print("Too few councillors are answering right now to convene, my lord.")
        return

    ground = _ground(topic)
    timeout = max(5, int(os.environ.get("DAME_COUNCIL_TIMEOUT", "45")))
    history: list[Turn] = []

    print(f"\n{BDIV}")
    print(f"  GUILD COUNCIL")
    print(f"  {' × '.join(a.upper() for a in agents)}")
    print(f"  {topic}")
    print(BDIV)

    for round_num in range(1, rounds + 1):
        print(f"\n{'  Round ' + str(round_num) + ' ':─^64}")
        transcript = "\n".join(
            f"  {turn.agent.upper()}: {turn.response}" for turn in history[-8:]
        )
        prompts: dict[str, str] = {}
        for agent in agents:
            if not history:
                prompts[agent] = (
                    f"{ground}\n\n"
                    f"Maxwell has convened a council on this topic: {topic}\n\n"
                    "Give your independent assessment. State the problem and one "
                    "recommended next action."
                )
            else:
                prompts[agent] = (
                    f"{ground}\n\n"
                    f"The previous round:\n{transcript}"
                    + f"\n\nYou are {agent.upper()}, speaking as Maxwell. "
                    "Challenge or refine the other answers independently. If you "
                    "propose a concrete change, prefix it with DECREE:."
                )

        print(
            f"  Dame dispatches {len(agents)} models together "
            f"(maximum {timeout}s each; Ctrl+C cancels them)."
        )
        progress = _ProgressDisplay(agents)
        try:
            responses = _parallel_turn(
                agents,
                prompts,
                timeout=timeout,
                on_progress=progress.update,
            )
        except KeyboardInterrupt:
            stopped = cancel_active_provider_processes()
            print(
                f"\n  Council cancelled. Dame stopped {stopped} provider "
                "process(es)."
            )
            return

        for agent in agents:
            response = responses.get(agent, f"{agent} request failed: no response")
            history.append(Turn(agent=agent, prompt=prompts[agent], response=response))
            print(f"\n  {agent.upper()}")
            for line in response.split("\n"):
                print(f"  {line}")

            if _failed(response):
                print("  [Dame dismissed this failed member and continued.]")
                continue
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
    print("  Dame is synthesizing the completed answers.")
    summary_progress = _ProgressDisplay(["dame"])
    try:
        summary = _parallel_turn(
            ["dame"],
            {"dame": summary_prompt},
            timeout=timeout,
            on_progress=summary_progress.update,
        )["dame"]
    except KeyboardInterrupt:
        stopped = cancel_active_provider_processes()
        print(
            f"\n  Summary cancelled. Dame stopped {stopped} provider process(es)."
        )
        return
    summary_author = "dame"
    if _failed(summary):
        usable = [turn.response for turn in history if not _failed(turn.response)]
        summary = "\n".join(f"- {response}" for response in usable[-4:]) or (
            "No council member returned a usable response."
        )
        summary_author = "available members"
    print(f"\n  PLAN (by {summary_author.upper()})")
    for line in summary.split("\n"):
        print(f"  {line}")

    print(f"\n{BDIV}")
    print("  Council adjourned. Decrees logged to ~/.local/share/dame/council/decrees.log")
    print(BDIV)
