#!/usr/bin/env python3
"""Run a bounded, unattended Macksie prototyping shift through Dame.

The overnight worker deliberately writes only below experiments/overnight.
Each model turn receives Dame's normal deny-by-default work envelope. The
supervisor stops on provider failure, timeout, unexpected repository writes,
or its wall-clock deadline.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

REPOSITORY = Path(__file__).resolve().parents[1]
OUTPUT_ROOT = REPOSITORY / "experiments" / "overnight"
STATE_ROOT = Path.home() / ".local" / "share" / "dame" / "overnight"
LOG_PATH = STATE_ROOT / "overnight.log"
STATE_PATH = STATE_ROOT / "state.json"
MAX_SHIFT_SECONDS = 8 * 60 * 60
JOB_TIMEOUT_SECONDS = 15 * 60
PAUSE_SECONDS = 20

TASKS = (
    (
        "event-envelope",
        """Work only below experiments/overnight/event-envelope. Build a small,
        dependency-light reference implementation and tests for a canonical
        Macksie signed-event proof encoding. Use explicit field framing or
        deterministic serialization, publish test vectors, and explain why
        ordinary JSON object order is insufficient. Do not integrate with
        production Core yet.""",
    ),
    (
        "public-voting",
        """Work only below experiments/overnight/public-voting. Build a
        deterministic public yes/no and single-choice voting simulator with
        eligibility proofs, quorum, integer thresholds, edit sequences,
        duplicate rejection, close times, and order-independent tally tests.
        Secret ballots are explicitly unsupported.""",
    ),
    (
        "offline-sync",
        """Work only below experiments/overnight/offline-sync. Prototype an
        append-only event reconciliation algorithm: exchange IDs, request
        missing events, accept identical duplicates, quarantine equal IDs with
        different hashes, and converge independent peers regardless of
        delivery order. Include executable tests.""",
    ),
    (
        "relay-machine",
        """Work only below experiments/overnight/relay-machine. Prototype a
        pure state machine for Macksie Relay delivery states: local, waiting,
        trusted-relay, received, expired, and revoked. Cover bounded retry,
        duplicate acknowledgement, expiry, and revocation with tests. Do not
        add networking.""",
    ),
    (
        "module-manifest",
        """Work only below experiments/overnight/module-manifest. Prototype a
        strict Macksie Workshop module-manifest parser and validator. Declare
        APIs, events, storage, network destinations, resource budgets,
        permissions, export, and uninstall hooks. Reject unknown permissions,
        unbounded budgets, secrets, and path traversal. Include tests and
        example manifests with no real credentials.""",
    ),
    (
        "interop-fixture",
        """Work only below experiments/overnight/interop-fixture. Create a
        two-peer Maxwell-and-Scarlett public voting interoperability fixture
        using generated test-only keys or abstract signers. Demonstrate
        offline votes, reversed synchronization order, duplicates, an
        ineligible third identity, a superseded vote, a post-close rejection,
        and identical final result hashes. Include a concise README and tests.
        Never use real keys or private data.""",
    ),
    (
        "kin-app",
        """Work only below experiments/overnight/kin-app. Design and build a
        dependency-free, runnable yellow-and-black prototype of Macksie Kin:
        the trusted family and relationship-permissions app. It must make
        relationship type, messaging permission, presence permission, album
        access, backup participation, and recovery authority separate explicit
        grants. Storage participation must mean opaque encrypted-fragment
        custody only and must never imply content keys or file access. Include
        a protected-child mode that rejects anonymous contact, a visible revoke
        flow, measurable redundancy/proof state, local/pending/synced/revoked
        states, accessible keyboard behavior, realistic empty/error states,
        and no real personal data. Add a protocol-focused test suite for its
        state transitions and a README that distinguishes working prototype
        behavior from production cryptography, federation, identity
        integration, and actual durable backup guarantees.""",
    ),
    (
        "kin-continuity",
        """Work only below experiments/overnight/kin-continuity. Prototype the
        three-peer Kin continuity ledger described in
        docs/KIN_CONTINUITY_LEDGER_V1.md using generated test-only identities
        and synthetic content. Model signed append-only events, causal parents,
        manifests, tombstones, device revocation, deterministic Merkle roots,
        missing-fragment repair, and a long-offline device returning. Prove in
        tests that valid current fragments repair while deleted resources,
        revoked access, and obsolete versions do not resurrect. Compression,
        encryption, and erasure coding may be explicit symbolic interfaces in
        this experiment; never claim they are production cryptography.""",
    ),
)

# The first real Macksie network is Maxwell and Scarlett. Harden Kin before
# lower-priority protocol experiments on every newly started shift.
KIN_PRIORITY = {"kin-app": 0, "kin-continuity": 1}
TASKS = tuple(sorted(TASKS, key=lambda task: KIN_PRIORITY.get(task[0], 2)))


def timestamp() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="seconds")


def log(message: str) -> None:
    STATE_ROOT.mkdir(parents=True, exist_ok=True)
    line = f"{timestamp()} {message}"
    with LOG_PATH.open("a", encoding="utf-8") as handle:
        handle.write(line + "\n")
    print(line, flush=True)


def status_paths() -> set[str]:
    completed = subprocess.run(
        ["git", "status", "--porcelain=v1", "-z"],
        cwd=REPOSITORY,
        check=False,
        capture_output=True,
    )
    if completed.returncode != 0:
        raise RuntimeError("git status failed")
    paths: set[str] = set()
    for entry in completed.stdout.decode("utf-8", errors="replace").split("\0"):
        if not entry:
            continue
        paths.add(entry[3:].split(" -> ")[-1])
    return paths


def write_state(*, status: str, task: str | None, completed: list[str], detail: str) -> None:
    STATE_ROOT.mkdir(parents=True, exist_ok=True)
    temporary = STATE_PATH.with_suffix(".tmp")
    temporary.write_text(
        json.dumps(
            {
                "updated_at": timestamp(),
                "pid": os.getpid(),
                "status": status,
                "current_task": task,
                "completed_tasks": completed,
                "detail": detail,
                "log": str(LOG_PATH),
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )
    os.chmod(temporary, 0o600)
    temporary.replace(STATE_PATH)


def provider_failed(answer: str) -> bool:
    lowered = answer.lower()
    return any(
        marker in lowered
        for marker in (
            "opencode request failed:",
            "timed out",
            "connection refused",
            "network error",
            "rate limit",
            "session limit",
            "authentication",
        )
    )


def run_shift() -> int:
    sys.path.insert(0, str(REPOSITORY))
    from dame.work_protocol import (  # pylint: disable=import-outside-toplevel
        WorkLimits,
        create_envelope,
        execute,
        save_envelope,
        save_result,
    )

    OUTPUT_ROOT.mkdir(parents=True, exist_ok=True)
    baseline = status_paths()
    started = time.monotonic()
    completed_tasks: list[str] = []
    log(f"shift started; baseline has {len(baseline)} uncommitted paths")

    for name, assignment in TASKS:
        if time.monotonic() - started >= MAX_SHIFT_SECONDS:
            write_state(
                status="complete",
                task=None,
                completed=completed_tasks,
                detail="Eight-hour deadline reached.",
            )
            log("deadline reached")
            return 0

        write_state(
            status="working",
            task=name,
            completed=completed_tasks,
            detail="Preparing bounded Dame work envelope.",
        )
        goal = f"""Overnight Macksie prototype: {name}.

{assignment}

This is an isolated experiment, not production. Read AGENTS.md and
~/.codex/MACKSIE_CONTEXT.md. Preserve every pre-existing change. Do not edit
outside experiments/overnight/{name}. Do not commit, push, deploy, use the
network, read secrets, or claim production readiness. Prefer Python standard
library or Rust with no new dependencies. Run bounded local tests. If this
experiment already exists, audit it instead of starting over: find one concrete
correctness, security, portability, or test-coverage weakness, improve it
without gratuitous rewrites, and record the remaining production boundary."""
        envelope = create_envelope(
            goal,
            REPOSITORY,
            mode="build",
            limits=WorkLimits(
                max_steps=24,
                max_runtime_seconds=JOB_TIMEOUT_SECONDS,
                max_cost_usd=0.0,
            ),
        )
        envelope_path = save_envelope(envelope)
        log(f"{name}: dispatched {envelope_path.name}")
        answer, model = execute(envelope, timeout=JOB_TIMEOUT_SECONDS)
        result_path = save_result(envelope, answer, model)
        log(f"{name}: result saved {result_path.name} via {model}")

        if provider_failed(answer):
            detail = f"{name} stopped on provider failure; see {result_path}."
            write_state(
                status="failed",
                task=name,
                completed=completed_tasks,
                detail=detail,
            )
            log(detail)
            return 2

        after = status_paths()
        new_outside = {
            path
            for path in after - baseline
            if not path.startswith("experiments/overnight/")
        }
        if new_outside:
            detail = (
                f"{name} stopped after unexpected paths appeared: "
                + ", ".join(sorted(new_outside))
            )
            write_state(
                status="failed",
                task=name,
                completed=completed_tasks,
                detail=detail,
            )
            log(detail)
            return 3

        completed_tasks.append(name)
        write_state(
            status="resting",
            task=None,
            completed=completed_tasks,
            detail=f"{name} complete; pausing before the next bounded task.",
        )
        time.sleep(PAUSE_SECONDS)

    write_state(
        status="complete",
        task=None,
        completed=completed_tasks,
        detail="All queued overnight prototypes completed.",
    )
    log("all queued prototypes completed")
    return 0


def show_status() -> int:
    if not STATE_PATH.exists():
        print("No overnight Dame shift has reported state yet.")
        return 1
    print(STATE_PATH.read_text(encoding="utf-8"), end="")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "command",
        nargs="?",
        choices=("run", "status"),
        default="run",
    )
    arguments = parser.parse_args()
    if arguments.command == "status":
        return show_status()
    return run_shift()


if __name__ == "__main__":
    raise SystemExit(main())
