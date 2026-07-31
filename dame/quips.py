"""Funny rotating status lines for DAME's spinner.

Pure flavor — none of these are load-bearing. Cycled while a backend is
thinking so waiting doesn't feel dead.
"""

import random

THINKING_QUIPS = [
    "Reticulating scrolls...",
    "Consulting the local goblin model...",
    "Sharpening semicolons...",
    "Arguing with the compiler...",
    "Waking up the qwen...",
    "Summoning a second opinion...",
    "Reading the whole repo, I promise...",
    "Counting tokens like sheep...",
    "Bribing the linter...",
    "Asking Codex what he thinks...",
    "Politely interrupting Claude...",
    "Receiving signals from the future...",
    "Checking if the Round Table is in session...",
    "Untangling merge conflicts (hypothetically)...",
    "Feeding the qwen more RAM...",
    "Double-checking this isn't a bad idea...",
    "Pretending to understand Rust lifetimes...",
    "Herding stray brackets...",
    "Cross-referencing three AIs and a hunch...",
    "Making sure the server didn't fall over...",
    "Peeking at git blame for context...",
    "Spinning up a council of one...",
    "Rummaging through ~/.macksie...",
    "Doing the thing you asked, mostly...",
    "Grepping in good faith...",
    "Waiting on a model from the future...",
    "Committing to a plan (not the code yet)...",
    "Weighing local vs. cloud, like a chef weighs salt...",
    "Making the Ward proud...",
    "Not hallucinating, probably...",
]

WORKING_VERBS = [
    "Reading",
    "Editing",
    "Writing",
    "Running",
    "Checking",
    "Reviewing",
    "Building",
    "Testing",
]


def random_quip() -> str:
    return random.choice(THINKING_QUIPS)


def working_line(verb: str, target: str) -> str:
    return f"→ {verb} {target}"
