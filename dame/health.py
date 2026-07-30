"""Dame's live provider health check.

`dame status`/`dame providers` only report whether a CLI tool is installed
on PATH — that tells Maxwell nothing about whether a provider can actually
answer right now. In practice the thing that breaks most often isn't a
missing binary, it's a model that's out of quota, rate-limited, or timing
out for the session. This module actually sends a tiny probe request to
each provider and classifies the real, current result, so Dame can tell
Maxwell which councillors are genuinely available before she delegates work
to them.
"""

from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass

from . import ledger
from .providers import (
    ask_claude_cli,
    ask_codex_read_only,
    ask_gemini_llm,
    ask_groq,
    ask_kiro_cli,
    ask_llm,
    ask_local,
)

# Kept intentionally tiny — this is a liveness probe, not a real request.
# A short, unambiguous ask keeps token/quota cost close to zero across every
# provider while still exercising the real request path (auth, network,
# rate limits) rather than just checking a binary exists on PATH.
PROBE_PROMPT = "Reply with exactly one word: OK"
DEFAULT_PROBE_TIMEOUT = 20

# opencode is deliberately not probed here: a real OpenCode turn spins up a
# full coding-agent sandbox/config, which is too heavy for a liveness check.
# `dame work plan "ping"` remains the way to check OpenCode specifically.
PROBEABLE_PROVIDERS = ("ollama", "claude", "codex", "groq", "gemini", "kiro", "llm")

# Substrings that show up in real quota/rate-limit errors across providers.
# This is the distinction Maxwell actually cares about: "out of data" for
# this session vs. a generic/transient failure.
_RATE_LIMIT_MARKERS = (
    "rate limit",
    "rate_limit",
    "usage limit",
    "usage_limit",
    "quota",
    "429",
    "too many requests",
    "credit balance",
    "insufficient_quota",
    "resource_exhausted",
    "overloaded",
    "capacity",
)


@dataclass(frozen=True)
class HealthResult:
    name: str
    status: str  # "ok" | "rate_limited" | "timeout" | "not_installed" | "error"
    detail: str
    model: str


def _classify(name: str, answer: str, model: str) -> HealthResult:
    lowered = answer.lower()
    if "request failed:" not in lowered:
        # _run_cli's success path returns exactly "{binary} returned no
        # output" when the process exited 0 with empty stdout — a real CLI
        # answering "OK" and a CLI silently producing nothing both look
        # identical to the "no 'request failed:' marker" check above.
        # Surface it as its own status rather than a false "ok" (caught
        # live: `dame health` reported kiro as OK when it had actually
        # returned nothing).
        if lowered.endswith("returned no output"):
            return HealthResult(name, "empty", answer, model)
        return HealthResult(name, "ok", answer.strip()[:200], model)

    if "not installed or not on path" in lowered:
        return HealthResult(name, "not_installed", answer, model)
    if "timed out after" in lowered:
        return HealthResult(name, "timeout", answer, model)
    if any(marker in lowered for marker in _RATE_LIMIT_MARKERS):
        return HealthResult(name, "rate_limited", answer, model)
    return HealthResult(name, "error", answer, model)


def check_provider(name: str, *, timeout: int = DEFAULT_PROBE_TIMEOUT) -> HealthResult:
    """Send one tiny real request to `name` and classify the outcome.

    Never raises — an unknown provider name comes back as its own error
    result rather than throwing, so a caller checking several providers in
    a loop doesn't need its own try/except per name.
    """

    try:
        if name == "ollama":
            answer, model = ask_local(PROBE_PROMPT, mode="whisper", timeout=timeout)
        elif name == "claude":
            answer, model = ask_claude_cli(PROBE_PROMPT, timeout=timeout)
        elif name == "codex":
            answer, model = ask_codex_read_only(PROBE_PROMPT, timeout=timeout)
        elif name == "groq":
            answer, model = ask_groq(PROBE_PROMPT, timeout=timeout)
        elif name == "gemini":
            answer, model = ask_gemini_llm(PROBE_PROMPT, timeout=timeout)
        elif name == "kiro":
            answer, model = ask_kiro_cli(PROBE_PROMPT, allow_tools=False, timeout=timeout)
        elif name == "llm":
            answer, model = ask_llm(PROBE_PROMPT, timeout=timeout)
        else:
            return HealthResult(name, "error", f"{name} is not a probeable provider", name)
    except Exception as error:  # noqa: BLE001 — a probe must never crash the caller
        result = HealthResult(name, "error", f"probe raised: {error}", name)
        ledger.record(result.name, result.status, result.detail)
        return result

    result = _classify(name, answer, model)
    ledger.record(result.name, result.status, result.detail)
    return result


def check_all(
    names: tuple[str, ...] = PROBEABLE_PROVIDERS,
    *,
    timeout: int = DEFAULT_PROBE_TIMEOUT,
) -> list[HealthResult]:
    """Probe every named provider concurrently — one real request each.

    Concurrent because a sequential pass over 6-7 CLIs, each with its own
    network round-trip, would take well over a minute; every provider has
    the same short deadline so one stuck CLI can't stall the others.
    """

    if not names:
        return []
    with ThreadPoolExecutor(max_workers=len(names)) as executor:
        results = list(executor.map(lambda name: check_provider(name, timeout=timeout), names))
    order = {name: index for index, name in enumerate(names)}
    return sorted(results, key=lambda result: order[result.name])


def pick_first_available(
    order: tuple[str, ...],
    *,
    timeout: int = DEFAULT_PROBE_TIMEOUT,
) -> tuple[HealthResult | None, list[HealthResult]]:
    """Health-check every candidate in `order` concurrently, then return the
    first one (by priority, not by response speed) that's actually
    answering right now, plus the full set of results so a caller can
    explain what got skipped and why.

    This is the "find a smarter AI that's actually working" primitive:
    instead of trying the most-preferred provider, waiting out its full
    timeout on a quota error, and only then falling back, Dame checks
    every candidate up front and picks the best one that's real right now.
    """

    results = check_all(order, timeout=timeout)
    by_name = {result.name: result for result in results}
    for name in order:
        result = by_name.get(name)
        if result is not None and result.status == "ok":
            return result, results
    return None, results


STATUS_LABELS = {
    "ok": "OK",
    "rate_limited": "OUT OF DATA",
    "timeout": "TIMED OUT",
    "not_installed": "NOT INSTALLED",
    "error": "ERROR",
    "empty": "EMPTY RESPONSE",
}


def render(results: list[HealthResult]) -> str:
    lines = ["Dame's Live Provider Check", "=========================="]
    for result in results:
        label = STATUS_LABELS.get(result.status, result.status.upper())
        detail = result.detail.strip().splitlines()[0] if result.detail.strip() else ""
        detail = detail[:100]
        lines.append(f"{label:<14} {result.name:<8} {detail}")
    ok_count = sum(1 for r in results if r.status == "ok")
    lines.append("")
    lines.append(f"{ok_count}/{len(results)} councillors answered just now.")
    return "\n".join(lines)
