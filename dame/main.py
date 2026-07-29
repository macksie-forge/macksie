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
    ask_claude,
    ask_claude_cli,
    ask_codex,
    ask_local,
    registry,
    summon_interactive,
)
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


def repository_root() -> Path:
    configured = os.environ.get("MACKSIE_ROOT")
    return Path(configured).expanduser() if configured else Path.home() / "macksie"


def record(prompt: str, answer: str, selected: Route, model: str) -> None:
    destination = data_home() / "conversation.jsonl"
    destination.parent.mkdir(parents=True, exist_ok=True)
    entry = {
        "timestamp": datetime.now().astimezone().isoformat(timespec="seconds"),
        "prompt": prompt,
        "answer": answer,
        "provider": selected.provider,
        "model": model,
        "mode": selected.mode,
    }
    with destination.open("a", encoding="utf-8") as handle:
        handle.write(json.dumps(entry, ensure_ascii=False) + "\n")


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


def summon_aid(provider: str, settings: Settings) -> None:
    """Temporarily yield Dame's terminal to Codex or Claude."""

    if provider not in ("codex", "claude"):
        raise ValueError("usage: dame summon aid codex|claude")
    if settings.safety == "safe":
        print(
            "The Vigil holds thee within these walls. Speak `dame regular` "
            f"before summoning {provider.title()} from beyond."
        )
        return

    print(
        f"Dame yields the watch to {provider.title()}. "
        "Exit that session to return to Dame."
    )
    succeeded, detail = summon_interactive(provider, str(repository_root()))
    if succeeded:
        print(f"{detail}. Dame resumes the watch.")
    else:
        print(f"Summoning failed: {detail}. Dame remains at the watch.")


def respond(prompt: str, settings: Settings) -> None:
    selected = route(prompt, settings)
    provider_prompt, evidence_used = grounded_prompt(prompt)
    print(
        f"[Dame: {selected.provider} / {selected.mode} / "
        f"{selected.task} — {selected.reason}]"
    )

    if selected.provider == "codex":
        envelope_path = handoff("codex", prompt, selected)
        print(f"Prepared Codex job envelope: {envelope_path}")

        if not gated_to_proceed(settings, "Send this to Codex now?"):
            return

        print("Codex rides forth on thy errand...")
        answer, model = ask_codex(job_envelope("codex", prompt, selected))
        save_result("codex", answer)
    elif selected.provider in ("claude", "roundtable"):
        if selected.provider == "claude" and selected.task == "ops":
            envelope_path = handoff("claude", prompt, selected)
            print(f"Prepared Claude job envelope: {envelope_path}")
            if not gated_to_proceed(
                settings, "Let Claude actually run commands and verify this?"
            ):
                return
            answer, model = ask_claude_cli(envelope_path.read_text(encoding="utf-8"))
            save_result("claude", answer)
        elif selected.provider == "claude":
            envelope_path = handoff("claude", prompt, selected)
            print(f"Prepared Claude job envelope: {envelope_path}")
            if not gated_to_proceed(settings, "Send this request to Claude now?"):
                return
            answer, model = ask_claude(prompt)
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
            cloud_answer, cloud_model = ask_claude(cloud_prompt)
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
    else:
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


def help_text() -> str:
    return """Dame — sworn servant of the Kingdom of Macksie, scalable and local-first

  dame                              Start a conversation
  dame "your request"               Ask Dame
  dame status                       Show brains, permissions, and providers
  dame providers                    Show provider abilities and data boundaries
  dame truth                        Inspect repository facts before making claims
  dame kingdom                      Check Directory and identity Cores
  dame self status                  Show Dame installation and brains
  dame self check                   Compile and test Dame
  dame self improve "goal"          Ask Codex for one scoped Dame improvement
  dame summon aid codex             Enter Codex directly; exit to return to Dame
  dame summon aid claude            Enter Claude directly; exit to return to Dame
  dame take over                    Read copied handoff; Codex acts, Claude reviews
  dame take over paste              Paste a handoff ending with END
  dame take over <file>             Import a handoff file
  dame mode whisper|local|deep|cloud|roundtable
  dame safe                          Stay completely local
  dame regular                       Prefer local; ask before online specialists
  dame safety safe|regular
  dame autonomy advise|assist|work
  dame scout models                  Research downloadable and online AI options
  dame version

Natural requests work too:
  dame "use your smallest brain and explain this"
  dame "think harder about this architecture"
  dame "stay offline and review this idea"
  dame "ask Codex to implement this"
  dame "ask Claude for a second opinion"
"""


def command(arguments: list[str]) -> int:
    settings = load_settings()
    if not arguments:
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
    try:
        if first in ("help", "-h", "--help"):
            print(help_text())
        elif first in ("version", "-v", "--version"):
            print(f"dame {__version__}")
        elif first == "status":
            show_status(settings)
        elif first == "providers":
            show_providers(settings)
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
            and len(arguments) == 3
            and arguments[1].lower() == "aid"
        ):
            summon_aid(arguments[2].lower(), settings)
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
