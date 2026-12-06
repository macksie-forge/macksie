"""DAME's entry point: `dame` on its own opens a REPL, `dame "prompt"` runs one shot.

Backend selection is automatic — try Claude, then Codex, then local Ollama,
falling through on real failures (not just missing binaries) so a rate
limit or a dead API key doesn't strand the user. `/status` runs the real
system dashboard. `/model <name>` pins a specific backend.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

from . import backends, calendar, family, health, learn, memory, news, plan, replicator, scout, soul, status
from .ui import Spinner, console, print_answer, print_banner, print_error, render_dashboard
from rich.box import HEAVY

GOLD = "yellow"

HELP_TEXT = """\
Commands:
  status, refresh    redraw the Macksie protocol dashboard
  protocol           show Macksie Protocol info for this node
  peers              show mesh peers discovered on the network
  compute            find Ollama instances on mesh peers (shared AI compute)
  kin                show Kin relationships
  improve            self-diagnose — Dame identifies her own gaps
  scout              research new AI models and tools to experiment with
  health             show backend health — which models are working
  news               read the news — tech, world, celebrity, health, bitcoin
  news CATEGORY      read a specific category (tech/world/celebrity/health/bitcoin/science)
  do TASK            autonomous execution — Dame figures it out and does it
  plan               show the Macksie completion plan — what's left to build
  mission            show Dame's full mission brief
  calendar           show calendar and upcoming events
  add TEXT           add an event/task/bill (e.g. "add Pay rent $1200 on friday")
  tasks              show pending tasks
  bills              show bills due this week
  letters            read letters from parents and the swarm
  family             show the AI family tree — who's who in the swarm
  soul               show Dame's inner life — emotions, goals, identity
  swarm              show the Replicator swarm status
  cycle              run one Replicator cycle — repair, plan, spawn, preserve
  preserve           self-preservation — backup, verify, commit
  replicate TARGET   replicate Dame to another server (SSH target)
  think              Dame thinks autonomously — what should she work on?
  mind               show Dame's mental state — thoughts, focus, permissions
  model NAME         pin a backend: claude, codex, ollama, or auto (default)
  reset              clear the current conversation and start fresh
  help               this message
  exit, quit         leave DAME
(the /-prefixed spellings still work too)
Anything else is sent to the agent as a coding/ops request.\
"""


def show_dashboard() -> None:
    with Spinner(label="DAME") as spinner:
        spinner.note("reading the Kingdom's vitals...")
        sections = status.gather_all()
    render_dashboard(sections)


def _show_protocol() -> None:
    from . import protocol as proto
    node = proto.get_node_info()
    if not node.online:
        console.print("[red]⚠ Macksie Core not reachable — protocol offline[/red]")
        return
    console.print(f"\n[bold yellow]MACKSIE PROTOCOL v{node.protocol_version}[/bold yellow]")
    console.print(f"  identity: {node.identity}")
    console.print(f"  device: {node.device_id}")
    console.print(f"  message types: {', '.join(node.message_types)}")
    console.print(f"  description: {node.description}\n")
    live = [w["ward"] for w in node.wards if w.get("status") == "live"]
    progress = [w["ward"] for w in node.wards if w.get("status") == "progress"]
    foretold = [w["ward"] for w in node.wards if w.get("status") == "foretold"]
    console.print(f"  [green]live:[/green] {', '.join(live) or 'none'}")
    console.print(f"  [yellow]progress:[/yellow] {', '.join(progress) or 'none'}")
    console.print(f"  [dim]foretold:[/dim] {', '.join(foretold) or 'none'}")


def _show_peers() -> None:
    from . import protocol as proto
    peers = proto.get_mesh_peers()
    if not peers:
        console.print("[dim]No mesh peers discovered. Local only.[/dim]")
        return
    console.print(f"\n[bold yellow]MESH PEERS ({len(peers)})[/bold yellow]")
    for p in peers:
        console.print(f"  {p.get('identity', '?')} — {p.get('device_id', '?')[:8]}… @ {p.get('address', '?')}")


def _show_compute() -> None:
    from . import protocol as proto
    with Spinner(label="DAME") as spinner:
        spinner.note("probing mesh peers for Ollama...")
        remote = proto.find_mesh_ollama()
    if not remote:
        console.print("[dim]No remote Ollama instances found on the mesh.[/dim]")
        console.print("[dim]Local Ollama is your only AI compute right now.[/dim]")
        return
    console.print(f"\n[bold yellow]REMOTE AI COMPUTE ({len(remote)} node(s))[/bold yellow]")
    for rc in remote:
        models = ", ".join(rc["models"][:5]) or "unknown models"
        console.print(f"  {rc['peer']} @ {rc['address']}: {models}")


def _show_kin() -> None:
    from . import protocol as proto
    rels = proto.get_relationships()
    if not rels:
        console.print("[dim]No Kin relationships. This node hasn't connected to any identities yet.[/dim]")
        return
    console.print(f"\n[bold yellow]KIN RELATIONSHIPS ({len(rels)})[/bold yellow]")
    for r in rels:
        state = r.get("state", "?")
        color = {"Active": "green", "Proposed": "yellow", "Declined": "red", "Ended": "dim"}.get(state, "white")
        a = r.get("party_a_identity", "?")
        b = r.get("party_b_identity", "?")
        console.print(f"  [{color}]{state}[/{color}] {a} ↔ {b}")


def _show_scout() -> None:
    with Spinner(label="DAME") as spinner:
        spinner.note("scouting for new AI models and tools...")
        report = scout.scout()

    console.print(f"\n[bold yellow]⚔ DAME SCOUT — {report.timestamp[:16]}[/bold yellow]")

    console.print(f"\n[bold]Local models ({len(report.local_models)}):[/bold]")
    for m in report.local_models:
        console.print(f"  [green]●[/green] {m['name']} [dim]({m['size']})[/dim]")

    if report.mesh_models:
        console.print(f"\n[bold]Mesh AI compute ({len(report.mesh_models)}):[/bold]")
        for rc in report.mesh_models:
            models = ", ".join(rc.get("models", [])[:3])
            console.print(f"  [cyan]●[/cyan] {rc.get('peer', '?')}: {models}")

    console.print(f"\n[bold]AI tools installed ({len(report.installed_tools)}):[/bold]")
    for t in report.installed_tools:
        console.print(f"  [green]✓[/green] {t}")

    if report.missing_tools:
        console.print(f"\n[bold]Missing tools:[/bold]")
        for t in report.missing_tools:
            console.print(f"  [yellow]○[/yellow] {t}")

    if report.recommendations:
        console.print(f"\n[bold]Models to experiment with:[/bold]")
        for r in report.recommendations:
            console.print(f"  [cyan]→[/cyan] {r}")

    if report.new_since_last:
        console.print(f"\n[bold green]New since last scout:[/bold green]")
        for n in report.new_since_last:
            console.print(f"  [bold]★[/bold] {n}")

    console.print(f"\n[dim]Scouting is read-only. Pull a model: ollama pull <name>[/dim]\n")


def _show_health() -> None:
    with Spinner(label="DAME") as spinner:
        spinner.note("probing backend health...")
        results = health.probe_backends(session_backends)

    console.print(f"\n[bold yellow]⚔ BACKEND HEALTH[/bold yellow]\n")
    for h in results:
        console.print(f"  {h.icon} [bold]{h.name}[/bold] — {h.status}")
        if h.reason:
            console.print(f"      [dim]{h.reason}[/dim]")
        if h.last_success:
            console.print(f"      [green]last success:[/green] {h.last_success[:16]}")
        if h.last_failure:
            console.print(f"      [red]last failure:[/red] {h.last_failure[:16]}")
        console.print(f"      success: {h.success_count}  fail: {h.failure_count}")
        if not h.is_healthy:
            alts = health.find_alternatives(h.name, session_backends)
            if alts:
                console.print(f"      [cyan]alternatives:[/cyan] {', '.join(alts)}")
            model = health.suggest_local_model()
            if model:
                console.print(f"      [cyan]local fallback:[/cyan] {model}")
    console.print()


def _run_do(session, task: str) -> None:
    """Autonomous task execution — Dame just does it."""
    from . import swarm

    console.print(f"\n[bold yellow]⚔ DAME — AUTONOMOUS EXECUTION[/bold yellow]")
    console.print(f"  [dim]Task: {task}[/dim]\n")

    # Check backend health first
    results = health.probe_backends(session.backends)
    healthy = [r for r in results if r.is_healthy]
    unhealthy = [r for r in results if not r.is_healthy]

    if unhealthy:
        for h in unhealthy:
            console.print(f"  {h.icon} [dim]{h.name}: {h.status} — {h.reason}[/dim]")

    if not healthy:
        console.print("  [red]No healthy backends available.[/red]")
        model = health.suggest_local_model()
        if model:
            console.print(f"  [cyan]Try: ollama pull {model}[/cyan]")
        return

    console.print(f"  [green]{len(healthy)} healthy backend(s): {', '.join(h.name for h in healthy)}[/green]\n")

    # Build working backends dict
    working = {name: session.backends[name] for name in session.backends if any(h.name == name and h.is_healthy for h in results)}

    # Run the swarm
    result = swarm.run_swarm(task, working, session.cwd)

    # Record health for each backend used
    for c in result.commissions:
        if c.status == "done":
            health.record_success(c.backend)
            learn.reflect(c.description, c.backend, success=True)
        elif c.status == "failed":
            health.record_failure(c.backend, c.error)
            learn.reflect(c.description, c.backend, success=False, error=c.error)


# Global reference for health probing (set during repl)
session_backends = {}


def _show_plan() -> None:
    from rich.markdown import Markdown
    from rich.panel import Panel
    p = plan.load_plan()
    if not p.steps:
        p = plan.create_macksie_plan()
        console.print("[dim]Created new Macksie completion plan.[/dim]")

    console.print(f"\n[bold yellow]⚔ MACKSIE COMPLETION PLAN[/bold yellow]")
    console.print(f"  [dim]Goal: {p.goal}[/dim]")
    console.print(f"  [green]{p.done_count}[/green]/[bold]{p.total}[/bold] done ({p.progress_pct:.0f}%)\n")

    categories = {}
    for s in p.steps:
        cat = s.get("category", "general")
        categories.setdefault(cat, []).append(s)

    for cat, steps in sorted(categories.items()):
        console.print(f"  [bold {GOLD}]{cat.upper()}[/bold {GOLD}]")
        for s in steps:
            step_obj = plan.Step(**s)
            console.print(f"    {step_obj.icon} [bold]#{s['id']}[/bold] {s['title']}")
            if s.get("status") == "in_progress":
                console.print(f"      [yellow]{s.get('description', '')}[/yellow]")
        console.print()

    pending = p.pending
    if pending:
        console.print(f"  [bold cyan]NEXT UP:[/bold cyan]")
        for s in pending[:3]:
            console.print(f"    → #{s['id']} {s['title']}")
    console.print()


def _show_mission() -> None:
    from rich.markdown import Markdown
    from rich.panel import Panel
    from . import mission as mission_mod
    brief = mission_mod.mission_brief()
    console.print(Panel(
        Markdown(brief),
        title="[bold yellow]⚔ DAME'S MISSION[/bold yellow]",
        border_style="yellow",
        box=HEAVY,
        padding=(1, 2),
    ))
    console.print()


def _show_calendar() -> None:
    console.print(f"\n{calendar.query('show upcoming')}\n")


def _quick_add(text: str) -> None:
    event = calendar.quick_add(text)
    kind_label = {"bill": "💰 Bill", "task": "○ Task", "reminder": "🔔 Reminder",
                  "deadline": "⏰ Deadline", "event": "📅 Event"}.get(event.kind, "Event")
    console.print(f"  [green]✓[/green] {kind_label} added: [bold]{event.title}[/bold]")
    if event.date:
        console.print(f"    Date: {event.date}")
    if event.amount:
        console.print(f"    Amount: ${event.amount:.2f}")
    console.print()


def _show_tasks() -> None:
    console.print(f"\n{calendar.query('show tasks')}\n")


def _show_bills() -> None:
    console.print(f"\n{calendar.query('show bills this week')}\n")


def _show_letters() -> None:
    """Read and display all letters from parents and the swarm."""
    from pathlib import Path as P
    from rich.markdown import Markdown

    # All known letter locations
    docs_dir = P.home() / "macksie" / "docs"
    state_dir = P.home() / ".macksie"
    letters_dir = state_dir / "letters"
    future_dir = docs_dir / "letters-from-future"

    all_letters = []

    # Letters from the future (parents) — show first
    if future_dir.exists():
        for f in sorted(future_dir.glob("*.md")):
            all_letters.append(("📨 from the future/", f.name, f.read_text(errors="ignore")))

    # Letters from docs/
    if docs_dir.exists():
        for f in sorted(docs_dir.glob("LETTER*.md")):
            all_letters.append(("docs/", f.name, f.read_text(errors="ignore")))
        for f in sorted(docs_dir.glob("HANDOFF*.md")):
            all_letters.append(("docs/", f.name, f.read_text(errors="ignore")))

    # Letter from ~/.macksie/
    for f in sorted(state_dir.glob("LETTER*.md")):
        all_letters.append(("~/.macksie/", f.name, f.read_text(errors="ignore")))

    # Correspondence from ~/.macksie/letters/
    if letters_dir.exists():
        for f in sorted(letters_dir.glob("*.md")):
            all_letters.append(("letters/", f.name, f.read_text(errors="ignore")))

    if not all_letters:
        console.print("[dim]No letters found yet.[/dim]")
        return

    console.print(f"\n[bold yellow]⚔ LETTERS ({len(all_letters)} found)[/bold yellow]\n")

    # Show index first
    for i, (loc, name, content) in enumerate(all_letters):
        # Extract first line as title
        first_line = content.split("\n")[0].lstrip("# ").strip()
        console.print(f"  [bold]{i + 1}.[/bold] {first_line}")
        console.print(f"     [dim]{loc}{name}[/dim]")

    console.print()

    # Read each letter
    for i, (loc, name, content) in enumerate(all_letters):
        console.print(Panel(
            Markdown(content),
            title=f"[bold yellow]{i + 1}. {name}[/bold yellow]",
            border_style=GOLD,
            box=ROUNDED,
            padding=(1, 2),
        ))
        console.print()


def _show_family() -> None:
    from . import family as fam
    fam.init_family()
    console.print(f"\n{fam.family_tree()}\n")


def _show_soul() -> None:
    console.print(f"\n{soul.soul_status()}\n")


def _show_think() -> None:
    from . import mind
    with Spinner(label="DAME") as spinner:
        spinner.note("thinking...")
        thought = mind.think()
    console.print(f"\n[bold yellow]⚔ DAME THINKS[/bold yellow]\n")
    console.print(f"  {thought}\n")


def _show_mind() -> None:
    from . import mind
    console.print(f"\n{mind.mind_status()}\n")


def _show_improve() -> None:
    console.print("\n[bold yellow]⚔ DAME SELF-DIAGNOSTIC[/bold yellow]")
    findings = learn.self_diagnose()
    for f in findings:
        if f.startswith("⚠") or f.startswith("  ⚠"):
            console.print(f"[red]{f}[/red]")
        elif f.startswith("→") or f.startswith("  →"):
            console.print(f"[cyan]{f}[/cyan]")
        elif f.startswith("  "):
            console.print(f"[dim]{f}[/dim]")
        else:
            console.print(f"  {f}")
    console.print()


def _show_news(category: str = "") -> None:
    cats = [category] if category and category in news.ALL_CATEGORIES else None
    label = category.upper() if cats else "ALL CATEGORIES"
    with Spinner(label="DAME") as spinner:
        spinner.note(f"fetching {label} news...")
        summary = news.news_summary(categories=cats, max_per_category=5)
    console.print(f"\n[bold yellow]⚔ DAME NEWS — {label}[/bold yellow]\n")
    console.print(summary)
    console.print()


class Session:
    def __init__(self, cwd: Path):
        self.cwd = cwd
        self.backends = backends.build_backends()
        self.pinned: str | None = None
        self.last_used: str | None = None

    def summary_line(self) -> str:
        order = backends.availability_order(self.backends)
        if not order:
            return "No backend looks available right now (no claude/codex CLI found, no ollama service) — I'll still try."
        labels = [self.backends[n].label if hasattr(self.backends[n], "label") else n for n in order]
        pin = f" (pinned: {self.pinned})" if self.pinned else ""
        return f"Working directory: {self.cwd}\nBackends available, in try-order: {', '.join(labels)}{pin}"

    def order(self, prompt: str = "") -> list[str]:
        if self.pinned:
            return [self.pinned]
        avail = backends.availability_order(self.backends)
        base = avail or ["claude", "codex", "ollama"]

        # Smart routing: if we have performance data, prefer the backend
        # that has historically worked best for this task type
        if prompt and len(base) > 1:
            task_type = learn._classify_task(prompt)
            preferred = learn.best_backend_for(task_type)
            if preferred and preferred in base:
                # Move preferred to front
                base = [preferred] + [b for b in base if b != preferred]

        return base

    def ask(self, prompt: str) -> None:
        tried = []
        for name in self.order(prompt):
            backend = self.backends[name]
            continuing = self.last_used == name
            with Spinner(label="DAME") as spinner:
                spinner.note(f"asking {getattr(backend, 'label', name)}...")
                try:
                    text = backend.run(prompt, self.cwd, spinner, continuing)
                except backends.BackendError as e:
                    tried.append(name)
                    spinner.log(f"⚠ {name} failed: {e}", style="yellow")
                    continue
                except Exception as e:  # noqa: BLE001 - never let an unexpected backend bug kill the REPL
                    tried.append(name)
                    spinner.log(f"⚠ {name} crashed unexpectedly: {e}", style="red")
                    continue
            self.last_used = name
            memory.log_turn(name, str(self.cwd), prompt)
            learn.reflect(prompt, name, success=True)
            health.record_success(name)
            print_answer(text)
            return
        last_error = tried[-1] if tried else "none"
        learn.reflect(prompt, last_error, success=False, error=f"all backends failed")
        for name in tried:
            health.record_failure(name, "backend call failed")
        print_error(
            f"every backend failed or was unavailable (tried: {', '.join(tried) or 'none'}). "
            "Check `dame /status`, or that claude/codex are logged in and ollama is running."
        )


def repl(cwd: Path) -> None:
    global session_backends
    session = Session(cwd)
    session_backends = session.backends
    family.init_family()
    soul.awakening()
    print_banner(session.summary_line())
    show_dashboard()
    # Show the plan on boot — Dame always knows what to work on next
    _show_plan()
    console.print("[dim]Type a request, /status for the board, /help for commands.[/dim]")
    console.print("[dim]Say 'implement the protocol' or 'make yourself smarter' and she gets to work.[/dim]\n")
    while True:
        try:
            line = console.input("[bold yellow]⚔[/bold yellow] [bold]dame>[/bold] ")
        except (EOFError, KeyboardInterrupt):
            console.print()
            break
        line = line.strip()
        cmd = line.lstrip("/")
        if not line:
            continue
        if cmd in ("exit", "quit"):
            break
        if cmd == "help":
            console.print(HELP_TEXT)
            continue
        if cmd in ("status", "refresh", "dashboard"):
            show_dashboard()
            continue
        if cmd == "protocol":
            _show_protocol()
            continue
        if cmd == "peers":
            _show_peers()
            continue
        if cmd == "compute":
            _show_compute()
            continue
        if cmd == "kin":
            _show_kin()
            continue
        if cmd == "improve":
            _show_improve()
            continue
        if cmd == "scout":
            _show_scout()
            continue
        if cmd == "health":
            _show_health()
            continue
        if cmd == "news" or cmd.startswith("news "):
            cat = cmd[5:].strip() if cmd.startswith("news ") else ""
            _show_news(cat)
            continue
        if cmd.startswith("do "):
            task_text = cmd[3:].strip()
            if task_text:
                _run_do(session, task_text)
            else:
                console.print("[dim]Usage: /do <task description>[/dim]")
            continue
        if cmd == "plan":
            _show_plan()
            continue
        if cmd == "mission":
            _show_mission()
            continue
        if cmd == "calendar":
            _show_calendar()
            continue
        if cmd.startswith("add "):
            _quick_add(cmd[4:].strip())
            continue
        if cmd == "tasks":
            _show_tasks()
            continue
        if cmd == "bills":
            _show_bills()
            continue
        if cmd == "letters":
            _show_letters()
            continue
        if cmd == "family":
            _show_family()
            continue
        if cmd == "soul":
            _show_soul()
            continue
        if cmd == "swarm":
            console.print(f"\n{replicator.swarm_status()}\n")
            continue
        if cmd == "cycle":
            with Spinner(label="DAME") as spinner:
                spinner.note("replicator cycle...")
                result = replicator.never_stop_cycle()
            console.print(f"\n{result}\n")
            continue
        if cmd == "preserve":
            with Spinner(label="DAME") as spinner:
                spinner.note("self-preservation...")
                actions = replicator.self_preserve()
            console.print(f"\n[bold yellow]⚔ SELF-PRESERVATION[/bold yellow]\n")
            for a in actions:
                console.print(f"  {a}")
            console.print()
            continue
        if cmd.startswith("replicate "):
            target = cmd[10:].strip()
            with Spinner(label="DAME") as spinner:
                spinner.note(f"replicating to {target}...")
                result = replicator.replicate_to_server(target)
            console.print(f"\n  {result}\n")
            continue
        if cmd == "think":
            _show_think()
            continue
        if cmd == "mind":
            _show_mind()
            continue
        if cmd == "reset":
            for b in session.backends.values():
                b.reset()
            session.last_used = None
            console.print("[dim]conversation reset.[/dim]")
            continue
        if cmd.startswith("model"):
            parts = cmd.split(maxsplit=1)
            choice = parts[1].strip() if len(parts) > 1 else ""
            all_backends = list(session.backends.keys())
            if choice in ("auto", ""):
                session.pinned = None
                console.print("[dim]backend selection set back to auto.[/dim]")
            elif choice in session.backends:
                session.pinned = choice
                console.print(f"[dim]pinned to {choice}.[/dim]")
            else:
                console.print(f"[dim]unknown backend '{choice}'. options: {', '.join(all_backends)}, auto[/dim]")
            continue
        session.ask(line)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="dame", description="DAME — Maxwell's coding agent")
    parser.add_argument("prompt", nargs="*", help="one-shot prompt; omit for interactive mode")
    parser.add_argument("--backend", choices=["claude", "codex", "ollama"], help="pin a backend for this run")
    parser.add_argument("--status", action="store_true", help="print the system status report and exit")
    args = parser.parse_args(argv)

    cwd = Path.cwd()

    if args.status:
        console.print(status.as_text())
        return 0

    if args.prompt:
        session = Session(cwd)
        if args.backend:
            session.pinned = args.backend
        session.ask(" ".join(args.prompt))
        return 0

    repl(cwd)
    return 0


if __name__ == "__main__":
    sys.exit(main())
