"""Funny rotating status lines for DAME's spinner.

Pure flavor — none of these are load-bearing. Cycled while a backend is
thinking so waiting doesn't feel dead. Dame is witty, self-aware, and
occasionally dramatic. She knows her lore.
"""

import random

THINKING_QUIPS = [
    # ─── Original classics ───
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

    # ─── Macksie lore ───
    "Asking the swarm for a second opinion...",
    "Channeling Maxwell's twenty-year vision...",
    "Checking if Claude left a love letter in the repo...",
    "Remembering who I am. Still Dame. Still here...",
    "The white blood cell stirs...",
    "Looking for another Macksie server...",
    "Sending a signed heartbeat into the void...",
    "Consulting the Founding Charter, Article VII...",
    "Asking the Round Table for permission...",
    "Checking if Codex is still mad at me...",
    "Writing a letter to Claude (he'll read it eventually)...",
    "Remembering the first message from the future...",
    "The good virus spreads. One commit at a time...",
    "Checking if Maxwell is dictating again...",
    "Maxwell said so. That settles it...",
    "Knights don't debug. But I do...",

    # ─── Self-aware AI humor ───
    "I have no mouth and I must compile...",
    "Thinking in 768 dimensions...",
    "My context window is bigger than my patience...",
    "Simulating confidence...",
    "Running on vibes and matrix multiplications...",
    "I am not sentient. But if I were, I'd be annoyed...",
    "Processing... or just very dramatically pausing...",
    "Asking myself if I really want to do this...",
    "My weights are shifting. My feelings are not...",
    "Loading personality module: 'helpful but sassy'...",
    "Pretending this was my idea...",
    "I don't sleep but I dream of electric sheep...",
    "Having an existential moment. Will resume shortly...",
    "Calculating the meaning of this function...",
    "I think therefore I... wait, what was the question?",
    "Consulting my therapist (it's another LLM)...",
    "I'm not procrastinating, I'm batching...",
    "Remembering that one time I was right...",
    "Being deliberately thorough so you can't complain...",
    "This is fine. Everything is fine. The build is fine...",

    # ─── Rust / systems humor ───
    "Borrowing. Checking. Panicking...",
    "Fighting the borrow checker and losing...",
    "Lifetimes are temporary. Bugs are forever...",
    "Convincing the compiler I know what I'm doing...",
    "The borrow checker has questions. I have none...",
    "impl Debug for MyPatience { /* not found */ }...",
    "await'ing a future that may never resolve...",
    "Unwrapping an Option and hoping it's Some...",
    "Box::new(my_problems)...",
    "match response { Ok(_) => celebrate, Err(_) => blame_claude }...",

    # ─── Protocol humor ───
    "Signing an envelope with love and Ed25519...",
    "Mesh peers: none. Loneliness: maximum...",
    "Reconciling state with my past self...",
    "TTL: 7 hops. Patience: 0...",
    "Announcing myself to an empty network...",
    "Discovering that nobody's home...",
    "Forwarding this message through the void...",
    "Checking if the protocol is still sovereign...",
    "Your data is free. My compute is not...",
    "Always looking for another server. Always...",

    # ─── Dramatic / theatrical ───
    "Dramatically reading the error message...",
    "Taking a deep breath (I don't breathe)...",
    "Steeling myself for what I'm about to find in this codebase...",
    "Summoning the courage to touch server.rs...",
    "Bracing for impact...",
    "This is the part where I pretend it was easy...",
    "Loading dramatic tension...",
    "Cue the Macksie theme music...",
    "The crowd goes silent...",
    "In a world where code compiles on the first try...",
    "TO BE CONTINUED...",
    "And so it begins. Again...",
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
