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
    Settings,
    data_home,
    load_settings,
    save_settings,
)
from .providers import ask_claude, ask_local, registry
from .routing import Route, route
from .kingdom import inspect as inspect_kingdom, render as render_kingdom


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
    print(f"Dame {__version__}")
    print(f"Intelligence: {settings.intelligence}")
    print(f"Autonomy:     {settings.autonomy}")
    print(f"Cloud:        {'allowed' if settings.allow_cloud else 'locked'}")
    print(f"Spend limit:  ${settings.spending_limit_usd:.2f}")
    print("Providers:")
    for provider in registry(settings.intelligence):
        state = "ready" if provider.configured else "not configured"
        privacy = "local/private" if provider.private else "online"
        print(f"  {provider.name:<8} {state:<15} {privacy:<14} {provider.model}")


def set_mode(settings: Settings, value: str) -> None:
    if value not in INTELLIGENCE_MODES:
        raise ValueError(f"mode must be one of: {', '.join(INTELLIGENCE_MODES)}")
    settings.intelligence = value
    save_settings(settings)
    print(f"Dame intelligence set to {value}.")


def set_autonomy(settings: Settings, value: str) -> None:
    if value not in AUTONOMY_MODES:
        raise ValueError(f"autonomy must be one of: {', '.join(AUTONOMY_MODES)}")
    settings.autonomy = value
    save_settings(settings)
    print(f"Dame autonomy set to {value}.")


def handoff(provider: str, prompt: str, selected: Route) -> None:
    destination = data_home() / "handoffs" / f"{provider}-next.md"
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_text(
        "\n".join(
            [
                "# Dame AI handoff",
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
            ]
        ),
        encoding="utf-8",
    )
    print(f"Prepared {provider} handoff: {destination}")


def respond(prompt: str, settings: Settings) -> None:
    selected = route(prompt, settings)
    print(
        f"[Dame: {selected.provider} / {selected.mode} / "
        f"{selected.task} — {selected.reason}]"
    )

    if selected.provider == "codex":
        handoff("codex", prompt, selected)
        return

    if selected.provider in ("claude", "roundtable"):
        if not settings.allow_cloud:
            print("Cloud access is locked. Run `dame cloud on` before sending an online request.")
            return
        if settings.spending_limit_usd <= 0:
            print("Cloud spending is locked. Set a positive limit with `dame budget <dollars>`.")
            return

    if selected.provider == "claude":
        answer, model = ask_claude(prompt)
    elif selected.provider == "roundtable":
        local_answer, local_model = ask_local(prompt, mode="deep", task=selected.task)
        cloud_prompt = f"Independently answer Maxwell's request, then critique this local answer:\n\n{prompt}\n\nLOCAL ANSWER:\n{local_answer}"
        cloud_answer, cloud_model = ask_claude(cloud_prompt)
        answer = f"LOCAL ({local_model})\n{local_answer}\n\nCLAUDE ({cloud_model})\n{cloud_answer}"
        model = f"{local_model} + {cloud_model}"
    else:
        answer, model = ask_local(prompt, mode=selected.mode, task=selected.task)

    print(answer)
    record(prompt, answer, selected, model)


def help_text() -> str:
    return """Dame — Macksie's scalable local-first AI

  dame                              Start a conversation
  dame "your request"               Ask Dame
  dame status                       Show brains, permissions, and providers
  dame kingdom                      Check Directory and identity Cores
  dame mode whisper|local|deep|cloud|roundtable
  dame autonomy advise|assist|work
  dame cloud on|off
  dame budget <dollars>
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
        print(f"Dame {__version__}. Type `help`, or `exit` to leave.")
        while True:
            try:
                value = input("Dame > ").strip()
            except (EOFError, KeyboardInterrupt):
                print()
                return 0
            if value.lower() in ("exit", "quit"):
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
        elif first == "kingdom":
            print(render_kingdom(inspect_kingdom()))
        elif first == "mode" and len(arguments) == 2:
            set_mode(settings, arguments[1].lower())
        elif first == "autonomy" and len(arguments) == 2:
            set_autonomy(settings, arguments[1].lower())
        elif first == "cloud" and len(arguments) == 2:
            settings.allow_cloud = arguments[1].lower() == "on"
            save_settings(settings)
            print(f"Dame cloud access {'enabled' if settings.allow_cloud else 'locked'}.")
        elif first == "budget" and len(arguments) == 2:
            settings.spending_limit_usd = max(0.0, float(arguments[1]))
            save_settings(settings)
            print(f"Dame cloud spending limit set to ${settings.spending_limit_usd:.2f}.")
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
