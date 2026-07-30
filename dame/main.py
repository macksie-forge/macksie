from __future__ import annotations

import json
import os
import sys
from datetime import datetime
from pathlib import Path

from . import __version__
from .config import (
    AUTONOMY_MODES,
    INTELLIGENCE_MODES,
    SAFETY_MODES,
    Settings,
    data_home,
    load_settings,
    save_settings,
)
from .providers import (
    ask_claude_cli,
    ask_codex,
    ask_codex_game,
    ask_codex_read_only,
    ask_gemini_llm,
    ask_groq,
    ask_kiro_cli,
    ask_llm,
    ask_gemini,
    ask_local,
    registry,
    summon,
    summon_interactive,
)
from .work_protocol import (
    create_envelope as create_work_envelope,
    execute as execute_work,
    is_local_model,
    parse_arguments as parse_work_arguments,
    save_envelope as save_work_envelope,
    save_result as save_work_result,
)
from .health import (
    PROBEABLE_PROVIDERS,
    STATUS_LABELS,
    check_all,
    pick_first_available,
    render as render_health,
)
from .agent import run_agent
from .ledger import render as render_ledger
from .game import generation_prompt, is_game_request, parse_game, run_game
from .routing import Route, route
from .kingdom import inspect as inspect_kingdom, render as render_kingdom
from .evidence import (
    has_risky_current_claim,
    inspect_repository,
    needs_repository_evidence,
    prompt_block as evidence_prompt_block,
    render as render_evidence,
)
from .selfcare import (
    checks as self_checks,
    improvement_envelope,
    render_checks as render_self_checks,
    status as self_status,
)
from .takeover import (
    claude_review_envelope,
    codex_envelope,
    preview as preview_handoff,
    read_handoff,
    save_incoming,
)
from .vision import context_block
from .monitor import print_once as print_stats, watch_loop, open_watch_window
from .council import run_council, PERSONAS as COUNCIL_PERSONAS
from .discovery import (
    load_state as load_discovery,
    render_state as render_discovery,
    render_log as render_discovery_log,
    run_scan as run_discovery_scan,
    record_research as record_discovery_research,
    extract_top_recommendation,
    apply_recommendation,
    _research_prompt as discovery_research_prompt,
)

RECENT_MEMORY_ENTRIES = 4
RECENT_MEMORY_CHARS = 6000


def repository_root() -> Path:
    configured = os.environ.get("MACKSIE_ROOT")
    return Path(configured).expanduser() if configured else Path.home() / "macksie"


def recent_memory() -> str:
    """Return a small, local-only conversation window for continuity.

    Conversation history is not evidence and must never be added to an online
    provider handoff. Malformed or unavailable history simply means Dame
    continues without memory.
    """

    source = data_home() / "conversation.jsonl"
    try:
        lines = source.read_text(encoding="utf-8").splitlines()
    except OSError:
        return ""

    exchanges: list[str] = []
    for line in lines[-RECENT_MEMORY_ENTRIES:]:
        try:
            entry = json.loads(line)
            prompt = str(entry["prompt"]).strip()
            answer = str(entry["answer"]).strip()
        except (KeyError, TypeError, ValueError, json.JSONDecodeError):
            continue
        if prompt and answer:
            exchanges.append(f"MAXWELL: {prompt}\nDAME: {answer}")

    memory = "\n\n".join(exchanges)
    if len(memory) > RECENT_MEMORY_CHARS:
        memory = memory[-RECENT_MEMORY_CHARS:]
    if not memory:
        return ""
    return (
        "\n\nRECENT LOCAL CONVERSATION MEMORY\n"
        "This is conversational context, not verified evidence. Use it for "
        "continuity, and prefer the current request and repository evidence "
        "when they differ.\n"
        f"{memory}"
    )


def record(prompt: str, answer: str, selected: Route, model: str) -> bool:
    destination = data_home() / "conversation.jsonl"
    entry = {
        "timestamp": datetime.now().astimezone().isoformat(timespec="seconds"),
        "prompt": prompt,
        "answer": answer,
        "provider": selected.provider,
        "model": model,
        "mode": selected.mode,
    }
    try:
        destination.parent.mkdir(parents=True, exist_ok=True)
        with destination.open("a", encoding="utf-8") as handle:
            handle.write(json.dumps(entry, ensure_ascii=False) + "\n")
    except OSError:
        return False
    return True


def show_status(settings: Settings) -> None:
    print(f"Dame {__version__}, reporting to my lord")
    print(f"Wit (intelligence):    {settings.intelligence}")
    print(f"Will (autonomy):       {settings.autonomy}")
    print(f"Vigil (safety):        {settings.safety}")
    print("Sworn councillors:")
    for provider in registry(settings.intelligence):
        if settings.safety == "safe" and not provider.private:
            state = "barred (vigil)"
        else:
            state = "ready" if provider.configured else "not yet sworn in"
        privacy = "local/private" if provider.private else "of the wider realm"
        print(f"  {provider.name:<8} {state:<17} {privacy:<20} {provider.model}")


def show_providers(settings: Settings) -> None:
    header = "Dame's Council of Sworn Providers"
    print(header)
    print("=" * len(header))
    for provider in registry(settings.intelligence):
        if settings.safety == "safe" and not provider.private:
            state = "barred while the Vigil holds"
        else:
            state = "ready" if provider.configured else "not yet sworn in"
        print(f"{provider.name} ({provider.kind}) — {state}")
        print(f"  Brain:        {provider.model}")
        print(f"  Where:        {provider.location}")
        print(f"  Capabilities: {', '.join(provider.capabilities)}")
        print(f"  Data:         {provider.data_policy}")


def show_health(names: list[str]) -> None:
    """dame health [provider ...] — actually ping providers right now.

    Unlike `dame status`/`dame providers` (which only check whether a CLI
    is installed), this sends one tiny real request to each provider and
    reports whether it's genuinely answering, out of quota, timing out, or
    missing — the thing Maxwell actually needs before delegating work,
    since running out of quota mid-session is the failure that keeps
    happening in practice.
    """
    requested = tuple(name.lower() for name in names if name.lower() in PROBEABLE_PROVIDERS)
    unknown = [name for name in names if name.lower() not in PROBEABLE_PROVIDERS]
    targets = requested or PROBEABLE_PROVIDERS
    print(f"Pinging {len(targets)} councillor(s) now — this makes real requests, one moment...")
    results = check_all(targets)
    print()
    print(render_health(results))
    if unknown:
        print(
            f"\n(Ignored unknown/unprobeable name(s): {', '.join(unknown)}. "
            f"Probeable: {', '.join(PROBEABLE_PROVIDERS)}, plus opencode via `dame work plan`.)"
        )


# Rough "most capable first" order for a general delegated goal — claude
# and gemini are the strongest general reasoners currently sworn in, groq
# is fast, kiro leans architectural, codex leans code. Override with
# DAME_DELEGATE_ORDER (comma-separated) if this stops matching reality.
DEFAULT_DELEGATION_ORDER = ("claude", "gemini", "groq", "kiro", "codex")


def delegation_order() -> tuple[str, ...]:
    override = os.environ.get("DAME_DELEGATE_ORDER")
    if not override:
        return DEFAULT_DELEGATION_ORDER
    return tuple(name.strip().lower() for name in override.split(",") if name.strip())


def run_delegate(goal: str, settings: Settings) -> None:
    """dame delegate "goal" — health-check every online councillor first,
    then actually send the goal to the first one that's genuinely
    answering right now, instead of guessing and eating a full timeout on
    whichever provider happens to be out of quota this session.
    """
    if not goal.strip():
        raise ValueError('usage: dame delegate "goal"')
    if settings.safety == "safe":
        raise PermissionError(
            "The Vigil holds thee within these walls — speak `dame regular` "
            "before delegating beyond this device."
        )

    order = delegation_order()
    print(f"Dame is testing {len(order)} councillor(s) to find one that answers right now...")
    chosen, results = pick_first_available(order)
    for result in results:
        if chosen is not None and result.name == chosen.name:
            continue
        label = STATUS_LABELS.get(result.status, result.status.upper())
        print(f"  skipped {result.name:<8} {label}")

    if chosen is None:
        print(
            "\nNo online councillor is answering right now — falling back "
            "to the local brain."
        )
        answer, model = ask_local(
            f"{context_block()}\n\nMaxwell's request: {goal}",
            mode=settings.intelligence,
        )
        print(f"\n{model}\n\n{answer}")
        return

    print(f"\nDelegating to {chosen.name.upper()} ({chosen.model}) — it answered the health check just now.")
    envelope = (
        f"{context_block()}\n\nDELEGATED REQUEST FROM MAXWELL (Dame chose this "
        f"councillor after a live health check)\n{goal}\n\n"
        "Return a direct answer and distinguish completed work from advice."
    )
    if chosen.name == "claude":
        answer, model = ask_claude_cli(envelope)
    elif chosen.name == "gemini":
        answer, model = ask_gemini_llm(envelope)
    elif chosen.name == "groq":
        answer, model = ask_groq(envelope)
    elif chosen.name == "kiro":
        answer, model = ask_kiro_cli(envelope, allow_tools=False)
    elif chosen.name == "codex":
        answer, model = ask_codex_read_only(envelope)
    else:
        answer, model = (f"{chosen.name} is not wired for delegation yet.", chosen.name)
    print(f"\n{model}\n\n{answer}")


def set_mode(settings: Settings, value: str) -> None:
    if value not in INTELLIGENCE_MODES:
        raise ValueError(f"mode must be one of: {', '.join(INTELLIGENCE_MODES)}")
    settings.intelligence = value
    save_settings(settings)
    print(f"So it shall be — Dame's intelligence is now set to {value}.")


def set_autonomy(settings: Settings, value: str) -> None:
    if value not in AUTONOMY_MODES:
        raise ValueError(f"autonomy must be one of: {', '.join(AUTONOMY_MODES)}")
    settings.autonomy = value
    save_settings(settings)
    print(f"By thy word — Dame's autonomy is now set to {value}.")


def set_safety(settings: Settings, value: str) -> None:
    if value not in SAFETY_MODES:
        raise ValueError(f"safety must be one of: {', '.join(SAFETY_MODES)}")
    settings.safety = value
    save_settings(settings)
    if value == "safe":
        print("Safe mode engaged — every thought and tool stays on this device.")
    else:
        print(
            "Regular mode engaged — Dame prefers local thought and asks before "
            "calling online specialists."
        )


def job_envelope(provider: str, prompt: str, selected: Route) -> str:
    return "\n".join(
        [
            "# Dame AI job envelope",
            "",
            f"Target: {provider}",
            f"Requested intelligence: {selected.mode}",
            f"Task type: {selected.task}",
            "",
            "## Maxwell's request",
            "",
            prompt,
            "",
            "## Rules",
            "",
            "- Inspect the actual repository before making claims.",
            "- Preserve all existing and uncommitted work.",
            "- Do not commit, push, deploy, purchase, or delete without explicit permission.",
            "- Return files changed, commands run, tests, limitations, and the next recommendation.",
            "",
            "## Macksie context",
            "",
            context_block(),
            "",
        ]
    )


def grounded_prompt(prompt: str) -> tuple[str, bool]:
    """Attach fresh read-only evidence when the question is about reality."""

    if not needs_repository_evidence(prompt):
        return prompt, False
    evidence = inspect_repository(repository_root())
    return f"{prompt}\n\n{evidence_prompt_block(evidence)}", True


def label_local_analysis(answer: str, evidence_used: bool) -> str:
    if evidence_used:
        labeled = (
            "[Truth Check: repository evidence inspected; live services not checked.]\n"
            f"{answer}"
        )
        if has_risky_current_claim(answer):
            labeled += (
                "\n\n[Truth Check warning: the model used live, deployment, test, "
                "or absolute language not proven by this repository snapshot. "
                "Treat that claim as unverified and run the relevant check.]"
            )
        return labeled
    return answer


def handoff(provider: str, prompt: str, selected: Route) -> Path:
    destination = data_home() / "handoffs" / f"{provider}-next.md"
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_text(job_envelope(provider, prompt, selected), encoding="utf-8")
    return destination


def roundtable_judge_prompt(
    request: str,
    local_answer: str,
    cloud_answer: str,
) -> str:
    return f"""You are Dame chairing the Macksie Round Table.

MAXWELL'S REQUEST
{request}

LOCAL MEMBER
{local_answer}

CLOUD MEMBER
{cloud_answer}

Produce one concise decision with exactly these headings:
AGREEMENT
DISAGREEMENT
DECISION
NEXT ACTION

Judge the claims; do not merely paste or summarize both answers. Prefer
verified facts, identify uncertainty, and choose one concrete next action."""


def unusable_answer(answer: str) -> bool:
    lowered = answer.strip().lower()
    return not lowered or "returned an empty response" in lowered or lowered.startswith(
        ("local ai request failed:", "claude request failed:")
    )


def roundtable_fallback(local_answer: str, cloud_answer: str) -> str:
    available = []
    if not unusable_answer(local_answer):
        available.append("local")
    if not unusable_answer(cloud_answer):
        available.append("cloud")
    source = " and ".join(available) if available else "no"
    return (
        "AGREEMENT\n"
        "A reliable comparison was not completed.\n\n"
        "DISAGREEMENT\n"
        "One or more members failed to return a usable answer.\n\n"
        "DECISION\n"
        f"Treat the {source} member output as unverified advice, not a Round Table decision.\n\n"
        "NEXT ACTION\n"
        "Retry the failed member and verify every referenced repository path before acting."
    )


def ensure_roundtable_structure(answer: str) -> str:
    required = ("AGREEMENT", "DISAGREEMENT", "DECISION")
    if any(heading not in answer for heading in required):
        return roundtable_fallback("", "")
    if "NEXT ACTION" not in answer:
        return (
            f"{answer.rstrip()}\n\n"
            "NEXT ACTION\n"
            "Verify the decision against repository evidence and define one bounded implementation milestone."
        )
    return answer


def save_result(provider: str, answer: str) -> Path:
    timestamp = datetime.now().astimezone().strftime("%Y%m%d-%H%M%S")
    destination = data_home() / "handoffs" / f"{provider}-result-{timestamp}.md"
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_text(answer, encoding="utf-8")
    return destination


def model_scout_envelope() -> str:
    return f"""# Dame Provider Scout Quest

Research current AI models and services that could strengthen Dame.

Prioritize:
- genuinely free or useful free-tier online models;
- downloadable open-weight models suited to this computer and future Android;
- tool calling, coding, vision, speech, embeddings, and private local use;
- license, context size, hardware requirements, privacy, rate limits, and cost;
- primary sources and current official documentation.

Rules:
- This is read-only research. Do not install, download, edit, deploy, or sign up.
- Do not send repository contents, conversations, secrets, or private data.
- Distinguish free, free-tier, trial, open-weight, and paid offerings precisely.
- Treat provider availability and pricing as changeable; include source links
  and the date checked.
- Recommend at most five experiments, ordered by value to Dame.

Macksie context:
{context_block()}
"""


def scout_models(settings: Settings) -> None:
    envelope = model_scout_envelope()
    selected = Route("claude", "cloud", "ops", "Provider Scout research")
    envelope_path = handoff("provider-scout", envelope, selected)
    print(f"Prepared Provider Scout Quest: {envelope_path}")

    if settings.safety == "safe":
        print("The Vigil holds — this Quest stays saved within the keep, unsent.")
        return
    if not gated_to_proceed(settings, "Let Claude research current AI providers now?"):
        return

    print("The Provider Scout rides...")
    answer, model = ask_claude_cli(envelope)
    result_path = save_result("provider-scout", answer)
    print(answer)
    print(f"Saved Provider Scout report: {result_path}")
    record("Scout current AI models and providers", answer, selected, model)


def confirm(question: str) -> bool:
    try:
        return input(f"{question} [y/N] ").strip().lower() in ("y", "yes")
    except (EOFError, KeyboardInterrupt):
        print()
        return False


def gated_to_proceed(settings: Settings, question: str) -> bool:
    """Applies Dame's autonomy setting before she actually acts (runs a
    provider that can execute real commands or spend money). Intelligence
    (which brain) and authority (whether she may act) are kept separate —
    this is the authority half."""

    if settings.autonomy == "advise":
        print(
            "Dame's will is set to 'advise' — she counsels but will not act "
            "herself. Speak `dame autonomy assist` to have her ask thy leave "
            "each time, or `dame autonomy work` to let her act on thy behalf."
        )
        return False
    if settings.autonomy == "assist":
        return confirm(question)
    return True


def do_summon(name: str, settings: Settings) -> None:
    """dame summon <anything> — open any tool, CLI or GUI."""
    # AI CLI agents are online; block if safe mode is set
    online_agents = {"codex", "claude", "opencode", "kiro", "aider", "llm", "sgpt"}
    if name.lower() in online_agents and settings.safety == "safe":
        print(
            f"The Vigil holds thee within these walls. Speak `dame regular` "
            f"before summoning {name.title()} from beyond."
        )
        return

    succeeded, detail = summon(name, str(repository_root()))
    if succeeded:
        print(f"{detail}. Dame resumes the watch.")
    else:
        print(f"Summoning failed: {detail}")


def run_work(arguments: list[str], settings: Settings) -> None:
    mode, model, goal = parse_work_arguments(arguments)
    envelope = create_work_envelope(
        goal,
        repository_root(),
        mode=mode,
        model=model,
    )
    envelope_path = save_work_envelope(envelope)
    print(f"Prepared Macksie AI Work Protocol job: {envelope_path}")
    print(f"  Mode:    {mode}")
    print(f"  Runtime: OpenCode")
    print(f"  Model:   {model or 'OpenCode selection'}")

    if settings.safety == "safe" and not is_local_model(model):
        print(
            "The Vigil holds — safe mode requires an explicit local model "
            "(ollama/..., lmstudio/..., or local/...). The job remains saved."
        )
        return
    if not gated_to_proceed(
        settings,
        f"Let Dame dispatch this {mode} job through OpenCode?",
    ):
        return

    print("Dame dispatches the bounded work envelope...")
    answer, model_label = execute_work(envelope)
    result_path = save_work_result(envelope, answer, model_label)
    print(answer)
    print(f"Saved work result: {result_path}")
    selected = Route("opencode", "cloud", "code", "Macksie AI Work Protocol")
    record(goal, answer, selected, model_label)


def play_game(settings: Settings) -> None:
    """Generate one fresh Codex adventure and run its validated data locally."""

    if settings.safety == "safe":
        print(
            "The Vigil keeps Codex beyond the walls, my lord. Speak "
            "`dame regular` before asking for a newly generated game."
        )
        return
    print("[Dame: asking Codex to dream up a new game...]")
    answer, model = ask_codex_game(generation_prompt())
    if answer.startswith("Codex request failed:"):
        print(answer)
        return
    try:
        game = parse_game(answer)
    except ValueError as error:
        print(f"Codex's game scroll was malformed: {error}. Ask again for a new game.")
        return
    selected = Route("codex", "cloud", "game", "explicit play request")
    record("Generate a new text game", f"Generated: {game.title}", selected, model)
    run_game(game)


def respond(prompt: str, settings: Settings) -> None:
    selected = route(prompt, settings)
    provider_prompt, evidence_used = grounded_prompt(prompt)
    print(
        f"[Dame: {selected.provider} / {selected.mode} / "
        f"{selected.task} — {selected.reason}]"
    )
    # Show a live hardware snapshot so you can see GPU/CPU/RAM while Dame thinks
    print_stats()

    if selected.provider == "codex":
        envelope_path = handoff("codex", prompt, selected)
        print(f"Prepared Codex job envelope: {envelope_path}")

        if not gated_to_proceed(settings, "Send this to Codex now?"):
            return

        print("Codex rides forth on thy errand...")
        answer, model = ask_codex(job_envelope("codex", prompt, selected))
        save_result("codex", answer)
    elif selected.provider == "kiro":
        envelope_path = handoff("kiro", provider_prompt, selected)
        tool_enabled = selected.task in {"ops", "android", "code", "research"}
        shift_kind = "tool-enabled shift" if tool_enabled else "consultation"
        print(f"Prepared Kiro {shift_kind}: {envelope_path}")
        question = (
            "Let Kiro use its CLI tools within the Macksie repository?"
            if tool_enabled
            else "Send this consultation to Kiro now?"
        )
        if not gated_to_proceed(settings, question):
            return
        answer, model = ask_kiro_cli(
            envelope_path.read_text(encoding="utf-8"),
            allow_tools=tool_enabled,
        )
        save_result("kiro", answer)
    elif selected.provider in ("claude", "roundtable"):
        # Tasks that need Claude to actually read files or run commands use
        # the CLI (-p flag). "ops" was already doing this; android, code, and
        # research tasks also need real file access, not a blind text prompt.
        CLI_TASKS = {"ops", "android", "code", "research"}
        if selected.provider == "claude" and selected.task in CLI_TASKS:
            envelope_path = handoff("claude", prompt, selected)
            print(f"Prepared Claude job envelope: {envelope_path}")
            if selected.task == "ops":
                question = "Let Claude actually run commands and verify this?"
            elif selected.task == "android":
                question = "Let Claude read the repository and review the Android app?"
            else:
                question = "Let Claude read the repository and work on this?"
            if not gated_to_proceed(settings, question):
                return
            answer, model = ask_claude_cli(envelope_path.read_text(encoding="utf-8"))
            save_result("claude", answer)
        elif selected.provider == "claude":
            envelope_path = handoff("claude", prompt, selected)
            print(f"Prepared Claude job envelope: {envelope_path}")
            if not gated_to_proceed(settings, "Send this request to Claude now?"):
                return
            answer, model = ask_claude_cli(envelope_path.read_text(encoding="utf-8"))
            save_result("claude", answer)
        else:
            envelope_path = handoff("roundtable-claude", provider_prompt, selected)
            print(f"Prepared Round Table job envelope: {envelope_path}")
            if not gated_to_proceed(settings, "Convene the local and cloud Round Table now?"):
                return
            local_answer, local_model = ask_local(
                provider_prompt, mode="local", task=selected.task
            )
            cloud_prompt = (
                f"{envelope_path.read_text(encoding='utf-8')}\n"
                "Answer independently. Do not defer to the local member."
            )
            cloud_answer, cloud_model = ask_claude_cli(cloud_prompt)
            answer, judge_model = ask_local(
                roundtable_judge_prompt(provider_prompt, local_answer, cloud_answer),
                mode="local",
                task="general",
            )
            if unusable_answer(answer):
                answer = roundtable_fallback(local_answer, cloud_answer)
            answer = ensure_roundtable_structure(answer)
            model = f"{local_model} + {cloud_model} -> judge:{judge_model}"
            save_result(
                "roundtable",
                (
                    f"# Dame's decision\n\n{answer}\n\n"
                    f"# Local member ({local_model})\n\n{local_answer}\n\n"
                    f"# Cloud member ({cloud_model})\n\n{cloud_answer}\n"
                ),
            )
    elif selected.provider == "llm":
        envelope_path = handoff("llm", provider_prompt, selected)
        print(f"Prepared llm job envelope: {envelope_path}")
        if not gated_to_proceed(settings, "Send this request to llm now?"):
            return
        print("Dispatching to the llm gateway...")
        answer, model = ask_llm(envelope_path.read_text(encoding="utf-8"))
        save_result("llm", answer)
    elif selected.provider == "gemini":
        envelope_path = handoff("gemini", provider_prompt, selected)
        print(f"Prepared Gemini job envelope: {envelope_path}")
        if not gated_to_proceed(settings, "Send this request to Gemini now?"):
            return
        print("Summoning the Gemini oracle...")
        answer, model = ask_gemini(envelope_path.read_text(encoding="utf-8"))
        save_result("gemini", answer)
    else:
        memory = recent_memory()
        if memory:
            provider_prompt = f"{memory}\n\nCURRENT REQUEST\n{provider_prompt}"
        answer, model = ask_local(
            provider_prompt, mode=selected.mode, task=selected.task
        )
        answer = label_local_analysis(answer, evidence_used)

    print(answer)
    record(prompt, answer, selected, model)


def improve_self(goal: str, settings: Settings) -> None:
    before = self_checks()
    print(render_self_checks(before))
    print()

    envelope = improvement_envelope(goal, before)
    selected = Route("codex", "cloud", "code", "Dame self-improvement")
    envelope_path = handoff("dame-self", envelope, selected)
    print(f"Prepared self-improvement envelope: {envelope_path}")

    if settings.safety == "safe":
        print("The Vigil holds — this Codex envelope is saved within the keep, unsent.")
        return
    if not gated_to_proceed(settings, "Let Codex improve Dame within this scope?"):
        return

    print("Dame petitions Codex to sharpen her own craft...")
    answer, model = ask_codex(envelope)
    result_path = save_result("dame-self", answer)
    print(answer)
    print(f"Saved result: {result_path}")
    print()
    print(render_self_checks(self_checks()))
    record(goal, answer, selected, model)


def take_over(argument: str | None, settings: Settings) -> None:
    incoming, source = read_handoff(argument)
    incoming_path = save_incoming(incoming)
    print(preview_handoff(incoming, source, incoming_path))
    print()
    if source in ("clipboard", "terminal paste") and not confirm(
        "Trust this imported text as the handoff to evaluate?"
    ):
        print("The shift is called off. The incoming handoff remains saved for thy inspection.")
        return

    codex_job = codex_envelope(incoming)
    codex_path = handoff(
        "takeover-codex",
        codex_job,
        Route("codex", "cloud", "code", "incoming shift handoff"),
    )
    print(f"Prepared Codex takeover envelope: {codex_path}")

    if settings.safety == "safe":
        print("The Vigil holds — this handoff is saved; no provider was summoned.")
        return
    if not gated_to_proceed(settings, "Let Codex take over this handoff?"):
        return

    print("Codex takes up the implementation shift...")
    codex_answer, codex_model = ask_codex(codex_job)
    codex_result = save_result("takeover-codex", codex_answer)
    print(codex_answer)
    print(f"Saved Codex result: {codex_result}")
    record(incoming, codex_answer, Route("codex", "cloud", "code", "takeover"), codex_model)
    print()

    review_job = claude_review_envelope(incoming, codex_answer)
    review_path = handoff(
        "takeover-claude",
        review_job,
        Route("claude", "cloud", "ops", "independent takeover review"),
    )
    print(f"Prepared Claude review envelope: {review_path}")
    if not gated_to_proceed(settings, "Let Claude independently review this shift?"):
        print("The shift halts after Codex. Claude's review remains prepared.")
        return

    print("Claude stands watch and reviews the shift...")
    claude_answer, claude_model = ask_claude_cli(review_job)
    claude_result = save_result("takeover-claude", claude_answer)
    print(claude_answer)
    print(f"Saved Claude result: {claude_result}")
    record(
        incoming,
        claude_answer,
        Route("claude", "cloud", "ops", "takeover review"),
        claude_model,
    )


def show_board(settings: Settings) -> None:
    """dame board — show active agent workstreams from git log and handoffs."""
    root = repository_root()
    lines = ["Dame Board — Active Workstreams", "================================"]

    # Recent commits grouped loosely by topic
    try:
        import subprocess as _sp
        result = _sp.run(
            ["git", "log", "--oneline", "--since=3 days ago", "--format=%h %s"],
            cwd=root, text=True, capture_output=True, timeout=10, check=False,
        )
        if result.returncode == 0 and result.stdout.strip():
            lines.append("\nRecent commits (last 3 days):")
            for line in result.stdout.strip().splitlines()[:15]:
                lines.append(f"  {line}")
        else:
            lines.append("\nRecent commits: none in last 3 days")
    except Exception:  # noqa: BLE001
        lines.append("\nRecent commits: unavailable")

    # Active handoff files
    handoffs_dir = data_home() / "handoffs"
    if handoffs_dir.exists():
        handoff_files = sorted(handoffs_dir.glob("*.md"), key=lambda p: p.stat().st_mtime, reverse=True)
        if handoff_files:
            lines.append("\nLatest handoffs (agent work in progress):")
            for hf in handoff_files[:6]:
                age_secs = int(__import__("time").time() - hf.stat().st_mtime)
                age = f"{age_secs // 3600}h ago" if age_secs >= 3600 else f"{age_secs // 60}m ago"
                lines.append(f"  {hf.name:<40} {age}")
        else:
            lines.append("\nHandoffs: none")
    else:
        lines.append("\nHandoffs: none yet")

    # Discovery top recommendation
    disc = load_discovery()
    if disc.top_recommendation:
        lines.append(f"\nDame's top pick:  {disc.top_recommendation}")
    if disc.last_scan:
        lines.append(f"Last model scan:  {disc.last_scan[:19]}")
    if disc.last_research:
        lines.append(f"Last research:    {disc.last_research[:19]}")

    # Active agents summary
    lines.append("\nKnown active agents:")
    lines.append("  Claude  → Android app (Kotlin/Compose, LAN relay)")
    lines.append("  Codex   → repository implementation (via dame take over)")
    lines.append("  Dame    → coordination, local analysis, discovery, research")
    lines.append("  Kiro    → architecture, cross-agent coordination")

    print("\n".join(lines))


def discover_command(arguments: list[str], settings: Settings) -> None:
    """Handle all `dame discover` subcommands."""
    sub = arguments[0].lower() if arguments else "show"

    if sub in ("show", "state", ""):
        state = load_discovery()
        if not state.last_scan:
            print("No discovery data yet. Running initial scan...")
            state = run_discovery_scan()
        print(render_discovery(state))

    elif sub == "scan":
        print("Scanning installed tools and models...")
        state = run_discovery_scan()
        print(render_discovery(state))
        print(f"\nScan complete. {len(state.tools)} tools checked, {len(state.models)} models tracked.")

    elif sub == "research":
        state = load_discovery()
        if not state.last_scan:
            print("Running initial scan first...")
            state = run_discovery_scan()

        prompt = discovery_research_prompt(state)

        local_mode = len(arguments) > 1 and arguments[1].lower() in ("--local", "local")
        if local_mode:
            # Free, on-device research pass — no cloud spend, no confirmation
            # gate needed, safe to run unattended (e.g. from a daily timer).
            print("Dame surveys the realm of AI herself, on her own local mind...")
            # Whisper-mode (qwen2.5:1.5b) is the model the keepwarm timer keeps
            # hot, and its lighter system prompt keeps prefill fast enough for
            # an unattended daily run — the heavier "local"/"deep" models with
            # the full context block can take minutes on CPU for this prompt.
            answer, model = ask_local(prompt, mode="whisper", task="research")
            recs = extract_top_recommendation(answer)
            record_discovery_research(
                summary=answer[:500],
                recommendations=recs,
                source="ollama-local",
                model=model,
            )
            print(answer)
            if recs:
                print(f"\nTop recommendation saved: {recs[0]}")
            return

        selected = Route("claude", "cloud", "research", "discovery research Quest")
        envelope_path = handoff("discovery-research", prompt, selected)
        print(f"Prepared research Quest: {envelope_path}")

        if settings.safety == "safe":
            print("The Vigil holds — research Quest saved but not sent.")
            return
        if not gated_to_proceed(settings, "Let Claude research new AI tools and models now?"):
            return

        print("The Scout rides forth to survey the realm of AI...")
        answer, model = ask_claude_cli(prompt)

        recs = extract_top_recommendation(answer)
        record_discovery_research(
            summary=answer[:500],
            recommendations=recs,
            source="claude-cli",
            model=model,
        )
        print(answer)
        if recs:
            print(f"\nTop recommendation saved: {recs[0]}")
        record(prompt, answer, selected, model)

    elif sub == "apply":
        state = load_discovery()
        if not state.top_recommendation:
            print("No recommendation on file. Run `dame discover research` first.")
            return
        rec = state.top_recommendation
        print(f"Top recommendation: {rec}")
        if not gated_to_proceed(settings, f"Apply this recommendation now?"):
            return
        success, detail = apply_recommendation(rec)
        if success:
            print(f"✓ {detail}")
            # Re-scan so the new model shows up
            run_discovery_scan()
        else:
            print(f"✗ {detail}")

    elif sub == "log":
        state = load_discovery()
        print(render_discovery_log(state))

    else:
        print(f"Unknown discover subcommand: {sub!r}")
        print("Usage: dame discover [scan|research|apply|log]")


def help_text() -> str:
    return """Dame — sworn servant of the Kingdom of Macksie, scalable and local-first

  dame                              Open the Lord's terminal command dashboard
  dame web                          Open the same dashboard in a browser tab
  dame chat                         Start a terminal conversation
  dame "your request"               Ask Dame
  dame status                       Show brains, permissions, and providers
  dame providers                    Show provider abilities and data boundaries
  dame health                       Actually ping every provider right now (who's out of data?)
  dame health claude groq           Ping specific providers only
  dame delegate "goal"              Health-check councillors, then send the goal to the first one that answers
  dame agent "goal"                 Dame's own tool loop: reads/writes files, runs commands, can delegate sub-tasks
  dame credits                      Show recent real provider reliability (who's actually been failing)
  dame work plan "goal"             Ask any configured model for a read-only plan
  dame work build "goal"            Let OpenCode implement under Dame's bounds
  dame work build model=p/m "goal"  Use a specific provider/model, including experimental
  dame council                      Convene Dame × Groq × Gemini × Claude concurrently
  dame council codex groq           Two-member council
  dame council codex claude groq    Three-member council
  dame council codex claude groq gemini  Four-way council (requires Gemini API key)
  dame council codex groq "topic"   Seed the council with a specific topic
  dame board                        Show active agent workstreams and handoffs
  dame watch                        Live CPU/RAM/GPU graph (Ctrl+C to stop)
  dame watch window                 Open dame watch in a new terminal window
  dame truth                        Inspect repository facts before making claims
  dame kingdom                      Check Directory and identity Cores
  dame discover                     Show discovery state (installed tools & models)
  dame discover scan                Scan installed tools and models right now
  dame discover research            Ask Claude what's new in AI tools and models
  dame discover apply               Apply the top recommendation (e.g. pull a model)
  dame discover log                 Show full discovery history
  dame self status                  Show Dame installation and brains
  dame self check                   Compile and test Dame
  dame self improve "goal"          Ask Codex for one scoped Dame improvement
  dame summon claude            Summon Claude CLI (yields terminal)
  dame summon codex             Summon Codex CLI (yields terminal)
  dame summon opencode          Summon OpenCode CLI (yields terminal)
  dame summon kiro              Summon Kiro CLI (yields terminal)
  dame summon gimp              Launch GIMP (background)
  dame summon chrome            Launch Chrome (background)
  dame summon <anything>        Summon any installed tool by name
  dame take over                    Read copied handoff; Codex acts, Claude reviews
  dame take over paste              Paste a handoff ending with END
  dame take over <file>             Import a handoff file
  dame mode whisper|local|deep|cloud|roundtable
  dame safe                          Stay completely local
  dame regular                       Prefer local; ask before online specialists
  dame safety safe|regular
  dame autonomy advise|assist|work
  dame scout models                  (legacy) research AI providers via Claude
  dame version

Natural requests work too:
  dame game
  dame play game
  dame "let's play"
  dame "do you want to play a game"
  dame "use your smallest brain and explain this"
  dame "think harder about this architecture"
  dame "stay offline and review this idea"
  dame "ask Codex to implement this"
  dame "ask Claude for a second opinion"
  dame "ask Kiro to examine this architecture"
  dame "what are the agents working on"
  dame "research new AI models"
"""


def command(arguments: list[str]) -> int:
    settings = load_settings()
    if not arguments:
        from .tui import run_tui

        run_tui(settings, repository_root())
        return 0

    if arguments[0].lower() == "web":
        from .dashboard import serve_dashboard

        serve_dashboard(settings, repository_root())
        return 0

    if arguments[0].lower() in ("chat", "talk"):
        arguments = arguments[1:]
        print(
            f"Dame {__version__}, at thy service, my lord. "
            "Speak `help`, or `exit` to take thy leave."
        )
        while True:
            try:
                value = input("Dame > ").strip()
            except (EOFError, KeyboardInterrupt):
                print()
                return 0
            if value.lower() in ("exit", "quit"):
                print("Fare thee well.")
                return 0
            if value:
                command(value.split())
        return 0

    first = arguments[0].lower()
    request = " ".join(arguments)
    try:
        if is_game_request(request):
            play_game(settings)
        elif first in ("help", "-h", "--help"):
            print(help_text())
        elif first in ("version", "-v", "--version"):
            print(f"dame {__version__}")
        elif first == "status":
            show_status(settings)
        elif first == "providers":
            show_providers(settings)
        elif first == "health":
            show_health(arguments[1:])
        elif first == "delegate":
            run_delegate(" ".join(arguments[1:]), settings)
        elif first == "agent":
            print(run_agent(" ".join(arguments[1:]), settings, repo_root=repository_root()))
        elif first == "credits":
            print(render_ledger())
        elif first in ("work", "forge"):
            run_work(arguments[1:], settings)
        elif first == "board":
            show_board(settings)
        elif first == "watch":
            if len(arguments) > 1 and arguments[1] in ("--window", "window"):
                if open_watch_window():
                    print("Dame Watch opened in a new terminal window.")
                else:
                    print("Could not find a supported terminal. Run `dame watch` directly in a split pane.")
            else:
                watch_loop()
        elif first == "council":
            # dame council [agent1 agent2 ...] ["topic"]
            # Default council mixes one local and three independent online models.
            known = set(COUNCIL_PERSONAS.keys())
            members = [a.lower() for a in arguments[1:] if a.lower() in known]
            topic_parts = [a for a in arguments[1:] if a.lower() not in known]
            if not members:
                members = ["dame", "groq", "gemini", "claude"]
            topic = " ".join(topic_parts) if topic_parts else (
                "Coordination plan for the Android-to-Linux vertical slice"
            )
            run_council(members, topic, settings)
        elif first == "discover":
            discover_command(arguments[1:], settings)
        elif first in ("truth", "evidence"):
            print(render_evidence(inspect_repository(repository_root())))
        elif first == "scout" and (len(arguments) == 1 or arguments[1].lower() == "models"):
            scout_models(settings)
        elif first == "kingdom":
            print(render_kingdom(inspect_kingdom()))
        elif first == "self" and len(arguments) >= 2:
            action = arguments[1].lower()
            if action == "status":
                print(self_status(settings))
            elif action == "check":
                print(render_self_checks(self_checks()))
            elif action == "improve" and len(arguments) >= 3:
                improve_self(" ".join(arguments[2:]), settings)
            else:
                raise ValueError(
                    "usage: dame self status|check|improve \"goal\""
                )
        elif (
            first == "summon"
            and len(arguments) >= 2
        ):
            do_summon(arguments[1].lower(), settings)
        elif first in ("takeover", "take-over"):
            take_over(arguments[1] if len(arguments) > 1 else None, settings)
        elif first == "take" and len(arguments) >= 2 and arguments[1].lower() == "over":
            take_over(arguments[2] if len(arguments) > 2 else None, settings)
        elif first == "mode" and len(arguments) == 2:
            set_mode(settings, arguments[1].lower())
        elif first == "autonomy" and len(arguments) == 2:
            set_autonomy(settings, arguments[1].lower())
        elif first in SAFETY_MODES and len(arguments) == 1:
            set_safety(settings, first)
        elif first == "safety" and len(arguments) == 2:
            set_safety(settings, arguments[1].lower())
        elif first == "cloud" and len(arguments) == 2:
            # Friendly migration for old muscle memory; no separate cloud
            # switch remains.
            set_safety(settings, "regular" if arguments[1].lower() == "on" else "safe")
        else:
            respond(" ".join(arguments), settings)
    except (ValueError, OSError) as error:
        print(f"Dame error: {error}", file=sys.stderr)
        return 2
    return 0


def main() -> int:
    return command(sys.argv[1:])


if __name__ == "__main__":
    raise SystemExit(main())
