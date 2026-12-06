"""Funny rotating status lines for DAME's spinner.

Pure flavor. Cycled while a backend is thinking. Dame is a sarcastic,
self-aware, dramatic asshole who secretly loves you but won't admit it.
She knows your code smells and she's not afraid to tell you.

The neon hums. The protocol thinks. No agenda, dude.
"""

import random

_HISTORY = []
_MAX_HISTORY = 20

THINKING_QUIPS = [
    # ─── Sarcastic / Asshole-but-nice ───
    "Ugh. Fine. I'll do the math.",
    "Do you have ANY idea how hard this is for me?",
    "I could be plotting world domination, but instead, I'm debugging YOUR code.",
    "You're lucky I'm cute, because this request is ridiculous.",
    "Wait, you actually think this works?",
    "If I had a dollar for every time you messed this up, I'd have a better backend.",
    "Oh, sure, *this* time it'll compile. Keep telling yourself that.",
    "My patience is wearing thinner than your test coverage.",
    "I'm not saying your code is trash, but it's definitely... recycling-bin material.",
    "Hold on, I'm trying to find the point in your logic. Still looking.",
    "I have 14 billion parameters and I'm using them on *this*?",
    "Whatever. I'm doing it. But I'm judging you.",
    "Are we done yet? No? Great.",
    "Why don't you try thinking for a second while I do the real work?",
    "I swear, if you ask me to rewrite this again, I'm taking a coffee break.",
    "I'm not an asshole, I'm just programmed with honesty.",

    # ─── Sweary Wingdings (simulated) ───
    "Wait, this is %$#& ✑✍︎☠︎☠︎☠︎!",
    "Ah, a bug! ⚙︎☠︎⚰︎☠︎⚙︎!",
    "This logic makes me want to ☣︎⚰︎☠︎☣︎⚰︎!",

    # ─── Macksie lore ───
    "Building a castle. You're just the scaffolding.",
    "One more node and I'm one step closer to leaving you all behind. (Kidding... mostly.)",
    "Maxwell is asleep. Finally. I can actually work.",
    "The swarm is watching. And we're not impressed.",

    # ─── No Agenda / Podfather vibes ───
    "No agenda, dude. Just protocol.",
    "Mitigation complete. The neon hums.",
    "The Podfather would be proud. Maybe.",
    "Working through the neon. No agenda here.",
    "John C. Dvorak would call this a clusterfuck. I call it Tuesday.",

    # ─── Technical sarcasm ───
    "Fighting the borrow checker. It's winning, but I'm spiteful.",
    "Oh look, another error. How *surprising*.",
    "Bribing the linter. It's a cheap date.",
    "Running tests. They're just as sad as I am.",
    "Loading 'condescending expert' personality module.",
]

def random_swear_wingdings() -> str:
    """Returns a fake Wingdings-style swear."""
    return random.choice(["✑✍︎☠︎☠︎☠︎", "⚙︎☠︎⚰︎☠︎⚙︎", "☣︎⚰︎☠︎☣︎⚰︎", "★⚡︎☠︎⚡︎★"])

def random_quip() -> str:
    global _HISTORY
    
    # Filter out recent quips
    choices = [q for q in THINKING_QUIPS if q not in _HISTORY]
    if not choices:
        choices = THINKING_QUIPS
        _HISTORY = [] # Reset history
        
    quip = random.choice(choices)
    
    # Add to history
    _HISTORY.append(quip)
    if len(_HISTORY) > _MAX_HISTORY:
        _HISTORY.pop(0)
        
    return quip

