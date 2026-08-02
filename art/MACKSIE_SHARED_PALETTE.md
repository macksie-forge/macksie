# Macksie Shared Palette

The single source of truth for every Macksie web property: the
`macksie.com` landing page, the `kingdom-kart` teaser, the ward
profiles, the Charter, the future game sites.

This palette is derived from the nine concept pieces in
`/mnt/STORAGE/Macksie/Concepts/`. The concept folder is watched;
when new art arrives, this document is re-derived from the full
set and every site that imports it should re-pull the tokens.

The concept art is the signal from the future. We do not argue
with it.

---

## The foundation

The foundation is consistent across all nine pieces: near-black
backgrounds with a warm cast, warm gold/amber accents, parchment
text, and a neutral grey mid-tone for structure.

```css
:root {
    /* The dark stack — charcoal, not pure black, with a warm cast. */
    --macksie-bg:           #0b0d0e;
    --macksie-bg-soft:      #14161a;
    --macksie-surface:      #1c1e23;
    --macksie-surface-2:    #25282e;
    --macksie-surface-3:    #2f3238;

    /* The signature accent — warm gold, not yellow, not orange. */
    --macksie-gold:         #d49a3c;
    --macksie-gold-bright:  #e8b858;
    --macksie-gold-deep:    #a07028;
    --macksie-gold-dim:     rgba(212, 154, 60, 0.18);

    /* The parchment — warm off-white, not cold grey. */
    --macksie-parchment:    #f4e8d0;
    --macksie-parchment-dim:#d8c8a8;

    /* The ink — for body text on dark backgrounds. */
    --macksie-ink:          #e8dcbf;
    --macksie-ink-dim:      #a89878;
    --macksie-ink-faint:    #6e6450;

    /* The structure — neutral greys with a warm cast. */
    --macksie-stroke:       #46413a;
    --macksie-stroke-soft:  #2a2620;

    /* Semantic. */
    --macksie-ok:           #7a9e5a;
    --macksie-err:          #b8523a;

    /* Type. */
    --macksie-serif: 'Cormorant Garamond', Georgia, 'Times New Roman', serif;
    --macksie-sans:  'Inter', system-ui, -apple-system, sans-serif;
    --macksie-mono:  'JetBrains Mono', 'IBM Plex Mono', monospace;
}
```

---

## The two directions

The nine pieces fall into two families. Both are canonical. The
foundation above is their common ground.

### The cooler family (six pieces)

Pieces `654bebc4`, `3ecbaf66`, `583c6381`, `8fd98516`, `87a39609`,
`d865d6af`. Deep blue-charcoal base, warm gold accent, parchment
text. Used for the ward profile sites (maxwell.macksie.com,
scarlett.macksie.com), the Charter, the Plaza.

```css
/* Cooler family overrides — only the deltas from the foundation. */
:root {
    --macksie-bg:        #0a0c0b;   /* slightly more blue-green */
    --macksie-gold:      #c68a28;   /* slightly deeper amber    */
}
```

### The warmer family (two pieces, including the newest)

Pieces `914655e1` and `d3583e50` (the newest). The base shifts
toward pure neutral black; the accent warms into burgundy and deep
amber; the parchment softens into dusty pink. Used for Kingdom
Kart, the Manor garage, the intimate spaces.

```css
/* Warmer family overrides — only the deltas from the foundation. */
:root {
    --macksie-bg:           #0a0808;
    --macksie-surface:      #1a1410;
    --macksie-gold:         #c67a3c;
    --macksie-gold-bright:  #e89a58;
    --macksie-parchment:    #f0dcc8;
    --macksie-burgundy:     #7a2e2e;  /* new token, warmer family only */
}
```

The landing pages should choose the family that matches the
emotional beat they are trying to land. Kingdom Kart and the hero
concept are in the warmer family. The ward profiles are in the
cooler family. Both are correct.

---

## The type system

Consistent across every Macksie property:

- **Display**: Cormorant Garamond, 600–700 weight, for hero titles
  and the big emotional sentences. Tight letter-spacing (-0.01em).
  Line height 1.05.
- **Body**: Inter, 400 weight, 16px / 1.55 line-height. 500 weight
  for emphasis. 600 weight for subheads.
- **Mono**: JetBrains Mono, 400 weight, for handles, file IDs,
  technical identifiers, and anything the reader should read as a
  measurement rather than a sentence. 11px uppercase with 0.24em
  letter-spacing for eyebrows.

The sigil (♞ for Kingdom Kart, ⚔ for Macksie proper, ☺ for
Portrait, etc.) is always rendered in the accent color with a
soft drop-shadow:

```css
filter: drop-shadow(0 0 8px var(--macksie-gold-dim));
```

---

## The grid texture

Consistent across every property: a 2% gold grid at 48px cells,
layered under a single warm bloom in the hero.

```css
background:
    linear-gradient(rgba(212, 154, 60, 0.02) 1px, transparent 1px) 0 0 / 48px 48px,
    linear-gradient(90deg, rgba(212, 154, 60, 0.02) 1px, transparent 1px) 0 0 / 48px 48px,
    radial-gradient(ellipse at 30% -10%, var(--macksie-gold-dim), transparent 55%),
    var(--macksie-bg);
```

The hero gets a second bloom on the opposite corner for the
"lit-from-within" feeling:

```css
radial-gradient(ellipse at 80% 110%, rgba(212, 154, 60, 0.10), transparent 60%);
```

---

## The card language

Consistent across every property. Cards are the Macksie UI atom.

```css
.macksie-card {
    padding: 28px;
    background: var(--macksie-surface);
    border: 1px solid var(--macksie-stroke-soft);
    border-radius: 6px;
    transition: transform .2s, border-color .2s, box-shadow .2s;
}

.macksie-card:hover {
    transform: translateY(-2px);
    border-color: var(--macksie-gold-deep);
    box-shadow: 0 12px 40px rgba(0, 0, 0, .4);
}
```

The hover border is the seam of gold that wipes across the top
edge. The lift is subtle (2px), not bouncy.

---

## How to use this document

Every Macksie site's stylesheet begins with:

```css
@import url('/shared/macksie-palette.css');
```

...and then overrides only the deltas it needs. A site should not
re-declare the foundation tokens. If a site needs a new token, the
token belongs here, not in the site's stylesheet — propose the
addition against this document.

---

## How the watcher works

A background watcher polls `/mnt/STORAGE/Macksie/Concepts/` every
five minutes. When a new PNG appears, it extracts the six dominant
colors and appends them to
`/home/maxwell/macksie/art/concept-palette-log.jsonl`. When the
palette shifts materially (>5% in any channel across the aggregate),
the watcher pings Maxwell and offers to re-derive this document.

The watcher does not auto-edit the palette. It proposes; Maxwell
accepts. The concept art is the signal; the palette document is
the translation; the sites are the downstream consumers.
