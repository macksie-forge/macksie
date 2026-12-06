# KILLER DEMO WORLD DESIGN

**Author:** Qwen (for Maxwell)
**Date:** 2026-08-02
**Status:** Design — execution spec for level designers and world builders
**Depends on:** `docs/THE_KILLER_DEMO.md` (canonical beats — do not change)

This document specifies every environment, interaction, and
transition the player experiences during beats 3–15 of the killer
demo. A level designer and a world builder should be able to execute
from this document alone without further direction.

---

## Table of contents

1. [The Plaza — Crownhollow](#1-the-plaza--crownhollow)
2. [The Manor — beats 4–6](#2-the-manor--beats-46)
3. [The Harp Tavern — beat 9](#3-the-harp-tavern--beat-9)
4. [The Outside — beat 10](#4-the-outside--beat-10)
5. [The Meeting — beats 11–12](#5-the-meeting--beats-1112)
6. [The Herald Board — beat 13](#6-the-herald-board--beat-13)
7. [The Faire Marketplace — beat 14](#7-the-faire-marketplace--beat-14)
8. [The Garage — beat 15](#8-the-garage--beat-15)
9. [The Overall Aesthetic](#9-the-overall-aesthetic)
10. [The Anti-Cheese Rules](#10-the-anti-cheese-rules)
11. [Performance Target](#11-performance-target)

---

## 1. The Plaza — Crownhollow

### The name

**Crownhollow.** A sheltered valley settlement — "hollow" for the
geography, "crown" for the Macksie tagline (*No overlords. Small
Crowns.*). Medieval enough to feel like a real place, not so
grandiose that it sounds like a theme park. Pronounced
CROWN-hollow, not crown-HOLLOW.

Signage in-world reads "Crownhollow" in Cormorant Garamond 600,
gold leaf on dark oak. No subtitle, no "Welcome to," no flourish.

### The mood

- **Time of day:** Late afternoon, golden hour. The sun is low
  and warm, casting long shadows from the west. The sky is a
  gradient from pale amber near the horizon to deep charcoal-blue
  overhead.
- **Lighting:** Warm directional light from the west at 15° above
  horizontal. Color temperature approximately 3200K. Fill light
  from the sky is cool-blue at low intensity. Lanterns on building
  facades are already lit — small amber pools of light that will
  matter more as the sun sets during longer play sessions.
- **Ambient sound:** Distant blacksmith hammering (slow, rhythmic,
  4-second intervals). Two or three overlapping conversation
  murmurs (unintelligible, warm). A dog barking once, far away.
  Footsteps on cobblestone — the player's own, crisp and present.
  A faint wind through the valley. No music yet — music belongs
  to Harp.
- **Weather:** Clear. A few high clouds catching gold light. No
  rain, no fog, no particle effects.

### The layout

Crownhollow Plaza is an irregular quadrilateral town square,
approximately 40m × 35m, paved in worn grey-brown cobblestone with
occasional moss in the joints. The square is not perfectly
rectangular — the northern edge angles slightly inward, giving the
space a natural, organic feel rather than a grid.

```
                    N
          ┌─────────┴──────────┐
          │                    │
          │   ┌──MANOR ROAD──┐ │
          │   │  (beat 4)    │ │
          │   └──────────────┘ │
          │                    │
     ┌────┤                    ├────┐
     │    │    C R O W N       │    │
     │    │       H O L L O W  │    │
     │    │                    │    │
  TAVERN  │     ┌────────┐    │  HERALD
  (Harp)  │     │ WELL   │    │  BOARD
  beat 9  │     │        │    │  beat 13
     │    │     └────────┘    │    │
     │    │                    │    │
     └────┤                    ├────┘
          │                    │
          │   ┌──FAIRE LANE──┐ │
          │   │  (beat 14)   │ │
          │   └──────────────┘ │
          │                    │
          │   ┌──GARAGE RD───┐ │
          │   │  (beat 15)   │ │
          │   └──────────────┘ │
          └─────────┬──────────┘
                    │
                    S
```

### Buildings around the square

Starting from the north edge and proceeding clockwise:

| Position | Building | Purpose | Beat |
|----------|----------|---------|------|
| North-center | Manor Road (archway) | Leads to the player's Manor | 4 |
| Northeast | The Cartographer's House | Decorative, closed door | — |
| East | The Crownhollow Herald | Bulletin board on exterior wall | 13 |
| Southeast | Faire Lane entrance | Open-air marketplace | 14 |
| South-center | The Garage | Large barn-style doors | 15 |
| Southwest | The Smithy | Decorative, anvil visible through window | — |
| West | The Harp & Hollow tavern | Music room | 9 |
| Northwest | The Waystone Inn | Decorative, warm light in windows | — |

The decorative buildings (Cartographer, Smithy, Waystone Inn) are
non-interactive facades with lit windows and subtle interior
animation (shadows moving behind curtains, candlelight flickering).
They exist to make Crownhollow feel like a real town, not a stage
set. They are candidates for future Forge-created interiors.

### The center

A stone well, approximately 1.2m in diameter, sits slightly
off-center in the square (shifted 2m east of true center to avoid
symmetry). The well has a low stone wall, a wooden cover, and a
small iron bucket on a hook. It is not interactive. It is a
landmark and a visual anchor for the player's spatial memory.

Beside the well, a wooden signpost with four directional arms:

```
         MANOR ROAD ↑
         HARPS & HOLLOW ←   → FAIRE LANE
         GARAGE ROAD ↓
```

The signpost text is gold leaf on dark oak, Cormorant Garamond 600,
all caps. Each arm points toward its destination.

### NPCs

Six to eight NPCs populate the square at any given time. They are
server-controlled bots with simple wander behaviors. They are not
quest givers. They do not have exclamation marks above their heads.
They do not speak to the player unless the player initiates (and
even then, they say only ambient dialogue — see anti-cheese rules).

| NPC | Appearance | Behavior |
|-----|-----------|----------|
| The Sweeper | Older woman, brown apron, broom | Sweeps the same 4m stretch near the well, back and forth |
| The Merchant | Man in a dark wool cloak, leather satchel | Walks slowly from Faire Lane to the Herald board and back |
| Two Children | Small figures, plain clothes | Chase each other in loose circles around the well |
| The Smith | Muscular figure, leather apron | Stands near the Smithy door, occasionally looks at the sky |
| The Reader | Seated figure on a bench near the Herald board | Reads a book, turns pages slowly |
| The Walker | Generic townsfolk, neutral clothing | Walks a slow loop around the entire square |

All NPCs wear muted earth tones — browns, dark greens, charcoal,
cream. No bright colors. No armor. No weapons visible. They are
civilians in a town, not adventurers.

During multiplayer sessions, real players walk the same square.
There is no visual distinction between a bot and a real player
except the nameplate (real players have their Macksie display name
floating subtly above their head in parchment text; bots have no
nameplate).

### The exits

Five paths lead away from the square:

1. **Manor Road** (north) — a cobblestone lane, 3m wide, lined
   with low stone walls and climbing ivy. Leads 30m to the Manor
   gate. The player's Manor is the only interactive building on
   this road. The road ends at a dead end — the Manor is the
   destination.

2. **Faire Lane** (southeast) — a wider packed-dirt path, 5m
   wide, with wooden stall frames visible ahead. Leads 20m to the
   marketplace.

3. **Garage Road** (south) — a gravel path, 4m wide, leading to
   a large barn structure. Leads 15m to the Garage doors.

4. **Herald Alley** (east) — a narrow stone path, 2m wide,
   leading to the side of the Herald building where the bulletin
   board is mounted. Leads 8m.

5. **The Harp & Hollow** (west) — the tavern door is directly on
   the square, no alley needed. The player walks to the door and
   enters.

### Transition to Manor (beat 3 → beat 4)

The player walks north from the well toward Manor Road. After 30m,
they reach a low stone archway with a wooden gate (always open).
Beyond the gate, a short garden path leads to the Manor front door.
No loading screen. No fade. The camera follows the player
continuously.

---

## 2. The Manor — beats 4–6

### The exterior

The Manor is a two-story half-timber house with a stone foundation
and a steeply pitched dark slate roof. It is not a castle. It is
not a mansion. It is a comfortable, well-maintained home — the
kind of house a person of moderate means in a medieval town would
own.

**Dimensions:** Approximately 10m wide × 8m deep × 7m to the
ridge.

**Materials:**
- Foundation: dressed grey stone, 0.6m high, flush mortar joints.
- Ground floor walls: white-washed wattle and daub between
  dark-stained oak timbers (half-timber pattern: vertical posts
  with diagonal braces).
- Upper floor: jettied (overhangs the ground floor by 0.4m), same
  half-timber construction.
- Roof: dark slate tiles, slightly irregular, with a single
  chimney on the east side.
- Front door: solid oak, 2m tall, with iron strap hinges and a
  ring pull. The door is always slightly ajar (the player's home;
  they are expected).
- Windows: two on the ground floor (flanking the door), three on
  the upper floor. Small-paned leaded glass with a warm amber
  tint. Interior light glows through them.

**The garden:** A narrow strip of garden (2m deep) runs along the
front of the house. A low stone wall (0.5m) separates it from the
road. Inside the wall: rosemary, lavender, and two small apple
trees. A stone path leads from the gate to the front door.

**The nameplate:** A small brass plate beside the door reads the
player's Macksie display name in Inter 500, engraved, no
decoration. For Maxwell: "Maxwell." No title, no "Lord," no
"House of." Just the name.

### The ground floor (beat 5 — the photo wall)

The player pushes through the front door into a warm, dim entry
hall. The transition is seamless — the door swings inward with a
soft creak, and the interior lighting takes over.

**The entry hall:**
- **Dimensions:** 3m wide × 4m deep × 2.8m ceiling.
- **Floor:** Wide oak planks, worn smooth, with a dark beeswax
  finish.
- **Walls:** Plastered and painted in `--macksie-parchment`
  (#f4e8d0), with a dark oak chair rail at 1m height and a dark
  oak baseboard.
- **Lighting:** Two wall-mounted iron sconces with amber candle
  light. No overhead light. The effect is warm and intimate.

**The photo wall — the "holy shit" moment:**

The left wall of the entry hall (3m wide × 2m tall) is the photo
wall. This is where the player's real desktop photos appear inside
the game world.

**Layout:** A salon-style hang — frames of varying sizes arranged
in an organic cluster, not a grid. The arrangement is procedurally
generated from the number of photos but follows these rules:

- **Frame count:** One frame per photo in the player's designated
  desktop photo directory, up to a maximum of 12. If fewer than 4
  photos exist, the wall shows 4 frames with the available photos
  and the rest are empty frames with a dark interior (representing
  "future memories").
- **Frame sizes:** Three sizes — small (20×25cm), medium
  (30×40cm), large (40×50cm). The largest photo is placed
  slightly above center. Smaller frames fill the surrounding space.
- **Frame style:** Dark oak, 2cm wide, with a thin gold inner
  liner (1mm). No ornate carving. Clean, simple, modern-enough to
  read as "picture frames" without breaking the medieval
  atmosphere. The gold liner is `--macksie-gold` (#d49a3c).
- **Photo rendering:** Each photo is rendered as a textured plane
  inside the frame, with a slight warm color grade applied (the
  same warm cast as the world lighting) so real-world photos feel
  like they belong in this world without looking filtered.
- **Spacing:** Frames are 3–8cm apart, with the tightest grouping
  near the center and slightly more space at the edges. The overall
  cluster occupies approximately 1.8m wide × 1.2m tall of wall
  space.

**The rest of the ground floor:**

Beyond the entry hall, the ground floor opens into a living space:

- **Main room:** 6m × 5m, with a stone fireplace on the east wall
  (a small fire burning, casting warm light). Two wooden chairs
  and a small table. A woven rug on the floor. Bookshelves along
  the east wall (decorative books, not interactive).
- **Kitchen alcove:** In the northeast corner, a small kitchen area
  with a wooden counter, a clay jug, and a bread loaf on a
  cutting board. Decorative only.
- **Staircase:** In the southeast corner, a straight-run wooden
  staircase leads up to the second floor. Fourteen steps, open
  risers, oak handrail with simple turned balusters. The stairs
  creak softly when the player walks up (spatial audio, 2–3
  creaks per step, randomized).

### The upstairs (beats 6–8)

The staircase opens onto a landing (2m × 2m) with three doors and
a window.

**The landing window:** Looks out over the garden and toward
Crownhollow Plaza. The player can see the well, the NPCs walking,
the rooftops. This is a visual reward — it connects the interior
to the world outside and reinforces that this is a real place.

**Door 1 — The Vault (beat 7):**

The left door opens into a small room (3m × 3m) with a single
chest on a stone pedestal in the center.

- **The chest:** Dark oak with iron banding and a heavy iron lock.
  Approximately 80cm × 50cm × 50cm. The lid is closed.
- **Interaction:** The player walks to the chest and presses the
  interact key (default E). The lid opens with a heavy creak.
  Inside, the Vault UI appears as an overlay — not a full-screen
  menu, but a translucent panel anchored to the chest in 3D space,
  showing the player's Vault contents (files, documents, backups).
  The panel uses the Macksie card language (dark surface, gold
  border on hover, parchment text).
- **Reveal moment:** As the chest opens, a brief subtitle appears
  at the bottom of the screen: *"Your Vault. Encrypted files that
  travel with you."* It fades after 3 seconds.
- **Lighting:** A single overhead iron lantern, brighter than the
  rest of the house. The Vault is a secure room; it is lit like
  one.

**Door 2 — Chronicle (beat 8):**

The center door opens into a study (3.5m × 3m) with a desk, a
chair, and a large leather-bound book open on the desk.

- **The book:** Thick, approximately 30cm × 40cm, bound in dark
  brown leather with gold-edged pages. It lies open on a wooden
  book stand on the desk.
- **Interaction:** The player approaches and presses interact. The
  camera moves to a close-up of the open pages. The left page
  shows recent Chronicle entries (events, achievements, records).
  The right page shows older entries, fading toward the spine. The
  text is rendered in Cormorant Garamond, as if hand-written in
  ink.
- **Reveal moment:** *"Chronicle. The memory of every room you've
  been in."* Fades after 3 seconds.
- **Lighting:** A desk candle (warm amber) and daylight from the
  window. The study feels quiet, private, scholarly.

**Door 3 — Harp music room (leads to beat 9):**

The right door opens onto a short hallway that leads to a back
staircase descending to the ground floor and out a side door. This
side door leads to a narrow path that connects to the tavern.

The transition: the player exits the Manor side door, walks along
a 10m cobblestone path between the Manor and the tavern, and enters
the tavern through its side entrance. No loading screen. The path
is lined with the same low stone wall and climbing ivy as Manor
Road.

---

## 3. The Harp Tavern — beat 9

### The name

**The Harp & Hollow.** Named for the Harp ward and the town.
Locals would call it "the Harp." The full name appears on the
sign hanging above the front door: a simple harp icon rendered in
gold on a dark oak board, with "THE HARP & HOLLOW" in Cormorant
Garamond 600 beneath it. No illustration of a harp — just the
word and a minimal line-art symbol.

### The interior

The player enters through the side door into a warm, low-ceilinged
tavern.

**Dimensions:** Approximately 12m × 8m × 3m ceiling.

**Layout:**

```
     SIDE DOOR (from Manor path)
          │
          ▼
    ┌─────────────────────────────┐
    │                             │
    │   ┌───┐  ┌───┐  ┌───┐     │
    │   │ T │  │ T │  │ T │     │  Tables (T)
    │   └───┘  └───┘  └───┘     │  6 round tables, 4 chairs each
    │                             │
    │         ┌─────────┐        │
    │         │ JUKEBOX │        │  The Jukebox — center-right
    │         └─────────┘        │
    │                             │
    │   ┌───┐  ┌───┐  ┌───┐     │
    │   │ T │  │ T │  │ T │     │
    │   └───┘  └───┘  └───┘     │
    │                             │
    │  ═══════════════════════    │  The Stage — raised 0.3m
    │  ║     S T A G E        ║  │  4m wide × 2m deep
    │  ═══════════════════════    │
    │                             │
    └──────────┬──────────────────┘
               │
          FRONT DOOR (to Plaza)
```

**Materials:**
- Floor: Wide oak planks, darker and more worn than the Manor.
  Some planks are slightly uneven.
- Walls: Exposed timber frame with dark plaster infill
  (`--macksie-surface` #1c1e23). No whitewash here — the tavern
  is darker, more intimate than the Manor.
- Ceiling: Exposed oak beams, 15cm × 20cm, with iron lanterns
  hanging from chains at 2m intervals.
- Bar: A long oak bar (4m) along the east wall, with three
  stools. Behind the bar: shelves of clay bottles (decorative),
  a tap, and a chalkboard menu (illegible from distance —
  decorative texture).

**Lighting:** Warm and low. The iron lanterns cast amber pools on
the tables. The stage has two additional lanterns on either side,
slightly brighter, creating a natural focal point. The overall
light level is lower than the Manor — this is a place for
conversation and music, not work.

**Ambient sound:** Low conversation murmur (louder than the Plaza,
more overlapping voices). The clink of cups. Occasional laughter
from a table. Footsteps on wood (hollower, more resonant than the
Manor's planks).

**NPCs:** Four to six NPCs seated at tables, in pairs or small
groups. They are talking (murmur only, no intelligible dialogue).
One NPC sits alone at the bar. The bartender stands behind the
bar, polishing a cup (looping animation).

### The jukebox

The jukebox is the centerpiece of the Harp & Hollow. It is not a
modern jukebox — it is a medieval reinterpretation of the concept.

**Appearance:** A tall, narrow cabinet (0.6m × 0.4m × 1.5m) made
of dark oak with brass fittings. The front face has:

- A small arched window at the top, behind which a warm light
  glows (representing the "now playing" indicator).
- A grid of 12 small brass buttons (3 × 4), each with a tiny
  engraved label (song titles from the player's Harp library).
- A coin slot at the bottom right (for Lightning tips — see
  below).

**Interaction:** The player approaches and presses interact. A
translucent overlay appears (same Macksie card language as the
Vault), showing the player's Harp music library. The list is
scrollable. Each entry shows:

- Song title (Cormorant Garamond 600)
- Artist name (Inter 400, smaller)
- Duration (JetBrains Mono, right-aligned)

The player selects a song. The jukebox begins playing it through
the tavern's spatial audio system. The music is audible from inside
the tavern and, at reduced volume, from the Plaza outside the
tavern door.

**Where the music comes from:** Harp is a Macksie ward — the
music streaming module. The jukebox reads the player's Harp
library (songs they have added, purchased, or received). In the
demo, the library contains 6–8 placeholder tracks (original
compositions or properly licensed music).

**How it is paid for:** When a song plays, a small Lightning
micro-payment is optionally sent to the artist. The coin slot on
the jukebox represents this. If the player has Treasury configured,
a small "tip" animation plays (a gold coin dropping into the
slot). If Treasury is not configured, the music still plays —
payment is optional, not a gate. The reveal subtitle: *"Harp.
Music that pays the people who made it."*

---

## 4. The Outside — beat 10

### The transition

The player exits the Harp & Hollow through the front door, which
opens onto Crownhollow Plaza.

**The door:** Heavy oak, same style as the Manor door but wider
(1.2m). It swings outward. The player pushes through.

**The lighting change:** Inside the tavern, the light was warm and
dim (approximately 50 lux equivalent). Outside, the late-afternoon
sun is still present but has moved lower — the golden hour has
deepened. The light is warmer and more orange than when the player
first spawned. Shadows are longer. The lanterns on the buildings
are more prominent now relative to the fading daylight.

This lighting shift is subtle but important — it signals the
passage of time and makes the world feel alive rather than static.

### What the player sees

Stepping out of the tavern, the player faces east across the
square. In their field of view:

- **Immediately ahead:** The stone well, with two NPCs walking
  past it.
- **Left (north):** Manor Road, the path back to their house.
- **Right (south):** The Garage, its large doors visible.
- **Straight ahead, past the well:** The Herald board on the east
  side of the square, with the Reader NPC still seated on the
  bench nearby.
- **Far right (southeast):** Faire Lane, with stall frames visible.

The ambient sound shifts from tavern interior (muffled
conversation, music) to exterior (the blacksmith's hammer, the
wind, the distant dog). The transition takes approximately 2
seconds — the tavern sound fades as the exterior sound rises.

---

## 5. The Meeting — beats 11–12

### How the other player appears

In the demo, the "other player" is a real player on the same
Kingdom server. If no real player is available (solo demo), the
server spawns a bot that behaves identically to a real player —
walking a natural path through the square, pausing at the well,
looking at the Herald board.

**Visual appearance:** The other player has a standard Kingdom
character model (same art style as the NPCs but with slightly more
detail — better clothing, a distinctive color accent). Above their
head floats their Macksie display name in parchment-colored text
(`--macksie-parchment` #f4e8d0, Inter 500, 14px equivalent, with
a soft drop shadow for legibility).

**The encounter:** The other player is walking through the square
when the demo player exits the tavern. They are on a path that
will bring them within 3m of the demo player. When they pass
close, a subtle proximity indicator appears — not a popup, but a
soft gold outline around the other player's nameplate, signaling
that interaction is available.

### The friend-add flow

**Step 1 — Open Portrait:**

The demo player presses the interact key while facing the other
player. A Portrait panel slides in from the right side of the
screen (not full-screen — approximately 40% of screen width,
anchored right). The panel shows:

- The other player's avatar (their Kingdom character portrait,
  rendered from the current camera angle).
- Their display name (Cormorant Garamond 700, large).
- Their Macksie handle (JetBrains Mono, smaller — e.g.,
  `scarlett@macksie.com`).
- Three action buttons at the bottom:
  - **Send Message** (Herald icon)
  - **Add Friend** (Portrait icon — a simple circle with a + )
  - **Block** (Sentinel icon — a small shield)

**Step 2 — Send Kin grant:**

The demo player selects "Add Friend." A confirmation appears within
the same panel:

```
Send a friend request to Scarlett?

This grants Scarlett read access to your public
Portrait. You can revoke this at any time.

    [ Cancel ]          [ Send ]
```

The language is deliberately Macksie-native — it says "grant"
because that is what Kin does. The player is not "adding a friend"
in the abstract; they are granting a specific permission.

**Step 3 — Confirmation:**

The demo player selects "Send." The panel updates:

```
Friend request sent to Scarlett.

She will see your public Portrait and can
accept or decline.
```

The Portrait panel slides away after 2 seconds.

**Step 4 — Acceptance (the other side):**

Within 3 seconds (in the demo, the other player's client
auto-accepts), a small notification appears in the bottom-left
corner of the screen:

```
Scarlett accepted your friend request.
She is now in your Portrait.
```

The notification uses the Macksie card language — dark surface
(`--macksie-surface` #1c1e23), gold left border (3px), parchment
text. It fades after 4 seconds.

**Step 5 — Visual confirmation:**

The other player's nameplate changes subtly — a small gold ring
appears around their name, indicating friend status. This is the
only visual change. No fireworks, no animation, no sound effect.
The relationship is recorded; the world acknowledges it quietly.

The reveal subtitle: *"Portrait. Your friends, not a platform's."*

---

## 6. The Herald Board — beat 13

### The appearance

The Herald bulletin board is mounted on the exterior east wall of
the Crownhollow Herald building, facing the square. It is a large
wooden board (1.5m wide × 1.2m tall) made of dark oak planks,
mounted at eye height (center at 1.5m from ground).

**The frame:** A 5cm oak frame with small brass corner fittings.
At the top center, a brass plate reads "HERALD" in Cormorant
Garamond 700, gold leaf.

**The notices:** Six to eight parchment notices are pinned to the
board with small brass tacks. They overlap slightly, creating a
natural, lived-in appearance. Some notices are slightly curled at
the edges. Each notice is approximately 15cm × 20cm.

**What the notices say:**

The notices represent real Herald posts. In the demo, they are
placeholders that demonstrate the concept:

| # | Notice text | Represents |
|---|------------|------------|
| 1 | "Guild meeting — Crown Hall, Friday eve. All members welcome." | A Guild announcement |
| 2 | "Looking for cartographer to map Beacon Woods. Good pay." | A community job posting |
| 3 | "Lost: grey cat, answers to Flint. Last seen near the Smithy." | A personal post |
| 4 | "New forge workshop open — all skill levels. Materials provided." | A Forge event |
| 5 | "Royal Circuit results: 1st Maxwell, 2nd Scarlett, 3rd Trinity." | A Chronicle-sourced result |
| 6 | "The Harp & Hollow — live music every Thursday. Tips go to the artist." | A Harp event |

The text on each notice is rendered in Cormorant Garamond 400,
dark ink (`--macksie-ink` #e8dcbf) on parchment
(`--macksie-parchment` #f4e8d0). Some notices have a small
sigil or icon in the corner (a harp for Harp events, a sword for
Melee results, a crown for Guild posts).

### Interaction

**Reading:** The player approaches the board and presses interact.
The camera moves to a close-up of the board. Each notice becomes
individually selectable — the player can click a notice to read it
at full size. The notice text is legible, not decorative.

**Pinning:** Below the board, a small shelf holds blank parchment
and a quill (decorative). The player can press a "Post" button
(appearing as a small UI element in the bottom-right of the
close-up view) to create a new notice. In the demo, this opens a
simple text input field styled as parchment with ink. The player
types a message and it appears pinned to the board.

**Unpinning:** The player can select their own posted notices and
remove them. Other players' notices cannot be unpinned (only the
author or a Sentinel moderator can remove a post).

**Reveal subtitle:** *"Herald. Publish to the people who matter
to you."*

---

## 7. The Faire Marketplace — beat 14

### The layout

Faire Lane opens into a wider area (approximately 15m × 20m) with
a row of market stalls along the east side and an open area on the
west side for foot traffic.

**The stalls:** Six stalls, each 2.5m wide × 2m deep × 2.5m tall,
spaced 1m apart. Each stall is a timber-frame structure with:

- A counter (1m high, oak planks).
- A canvas awning (dark brown, supported by oak poles).
- A back wall of rough-sawn planks with shelves.
- A hanging sign above the awning (oak board, gold leaf text).

```
  FAIRE LANE
  (from Plaza)
      │
      ▼
  ┌────────────────────────────────────────┐
  │                                        │
  │  ┌──────┐ ┌──────┐ ┌──────┐           │
  │  │STALL │ │STALL │ │STALL │  ← East   │
  │  │  1   │ │  2   │ │  3   │    wall   │
  │  └──────┘ └──────┘ └──────┘           │
  │                                        │
  │         (open walking area)            │
  │                                        │
  │  ┌──────┐ ┌──────┐ ┌──────┐           │
  │  │STALL │ │STALL │ │STALL │           │
  │  │  4   │ │  5   │ │  6   │           │
  │  └──────┘ └──────┘ └──────┘           │
  │                                        │
  └────────────────────────────────────────┘
```

### What is for sale

Each stall represents a category of Faire listings. In the demo,
the items are placeholders that demonstrate the concept:

| Stall | Name | Items | Represents |
|-------|------|-------|------------|
| 1 | The Cartographer | Hand-drawn maps of Crownhollow and surrounding terrain | Digital art / downloads |
| 2 | The Clothier | Dyed wool cloaks, embroidered patches, character cosmetics | Cosmetics / avatar items |
| 3 | The Instrument Maker | Small harps, flutes, lutes (decorative objects for Manor) | Manor decorations |
| 4 | The Scribe | Bound journals, wax seals, ink sets | Communication tools (Herald stationery) |
| 5 | The Provisioner | Dried meats, cheese wheels, bread (consumable buffs) | Game items |
| 6 | The Tinker | Small mechanical toys, clockwork birds, puzzles | Forge creations |

Each stall has 3–4 items displayed on the shelves and counter.
Items are 3D models appropriate to the stall's theme.

### Interaction

The player approaches a stall and presses interact. A Faire panel
slides in (same 40% width, right-anchored, as the Portrait panel),
showing:

- Stall name (Cormorant Garamond 700)
- Seller's Macksie handle (JetBrains Mono)
- Item list, each with:
  - Item name (Inter 500)
  - Price in sats (JetBrains Mono, right-aligned — e.g., "500 sats")
  - A "Buy" button

### The Lightning integration

When the player selects "Buy":

1. A confirmation appears:
   ```
   Buy "Crownhollow Map" from The Cartographer?

   Price: 500 sats
   Seller: aldrich@macksie.com
   Payment: Lightning

       [ Cancel ]          [ Pay ]
   ```

2. The player selects "Pay." A brief animation plays — a small
   gold coin icon travels from the bottom of the panel to the
   seller's name, with a soft chime sound (a single bell tone,
   warm, not shrill).

3. The panel updates:
   ```
   Payment sent. 500 sats → aldrich@macksie.com

   "Crownhollow Map" is now in your Vault.
   ```

4. The item appears in the player's Vault (accessible from the
   Manor chest).

If Treasury is not configured, the "Pay" button is replaced with
"Configure Treasury" — the player cannot complete the purchase
without a Lightning wallet, but the interface shows them what they
would buy and how.

**Reveal subtitle:** *"Faire. Buy from people, not platforms."*

---

## 8. The Garage — beat 15

### The exterior

The Garage is a large, single-story timber building at the south
end of Crownhollow Plaza. It is distinctly different from the
other buildings — larger, more utilitarian, with a barn-like
character.

**Dimensions:** Approximately 8m wide × 10m deep × 5m to the
ridge.

**Materials:**
- Walls: Vertical timber planks, dark-stained (darker than the
  half-timber buildings — `--macksie-surface-2` #25282e equivalent
  in wood stain).
- Roof: Corrugated iron (the only iron roof in Crownhollow — a
  deliberate visual signal that this building is different, more
  industrial).
- Door: A large double door (3m wide × 3.5m tall) made of heavy
  oak planks with iron cross-bracing. The doors are closed.

**The sign:** Above the door, a wooden board reads "THE GARAGE"
in Cormorant Garamond 700, gold leaf. Below the text, a small
kart icon — a simple line drawing of a wheel and axle, not a
cartoon kart.

### The interior

The player approaches the Garage doors and presses interact. The
doors swing open slowly (2-second animation, heavy creak),
revealing the interior.

**Dimensions:** The full 8m × 10m interior, open plan.

**Layout:**

```
  GARAGE DOORS (open)
  ┌──────────────────────────┐
  │                          │
  │                          │
  │      ┌────────────┐      │
  │      │            │      │
  │      │    KART    │      │  The kart, centered
  │      │            │      │  on a stone pad
  │      └────────────┘      │
  │                          │
  │  ┌──────┐    ┌──────┐    │
  │  │ TOOLS│    │ PARTS│    │  Workbench (left)
  │  └──────┘    └──────┘    │  Parts shelf (right)
  │                          │
  │        ┌──────────┐      │
  │        │ WORKBENCH│      │  Central workbench
  │        └──────────┘      │
  │                          │
  └──────────────────────────┘
```

**Materials:**
- Floor: Packed earth with a stone pad (2m × 3m) in the center
  where the kart sits.
- Walls: Same vertical timber as exterior, with iron hooks holding
  tools (wrenches, hammers, rope — decorative).
- Lighting: Two large iron lanterns on either side of the kart,
  brighter than anywhere else in Crownhollow. The Garage is a
  workshop; it needs light.

**The kart:**

A single kart sits on the stone pad. It is a stylized medieval
interpretation of a racing kart — wooden frame, iron-rimmed
wheels, a small sail-like banner on the back displaying the
player's crest. The kart is painted in the warmer family palette
(`--macksie-surface` #1a1410 with `--macksie-gold` #c67a3c
accents).

The kart is not a SuperTuxKart model literally dropped into
Veloren. It is a Kingdom-native representation — what a racing
vehicle would look like if it were built by a medieval craftsman
who understood the concept of a kart.

**The "drive away" prompt:**

When the player approaches the kart, a prompt appears:

```
         ┌─────────────────────────────┐
         │                             │
         │     Enter Kingdom Kart      │
         │                             │
         │   Your identity, your       │
         │   friends, your crest.      │
         │                             │
         │      [ Enter ]              │
         │                             │
         └─────────────────────────────┘
```

The prompt uses the Macksie card language — dark surface, gold
border, parchment text. "Enter Kingdom Kart" is in Cormorant
Garamond 700.

### The transition

When the player selects "Enter":

1. The camera pulls back slightly, framing the kart and the open
   Garage doors.
2. The Garage doors open wider (they were half-open; now they open
   fully, revealing bright daylight beyond).
3. The camera moves forward, into the kart — a smooth 2-second
   dolly toward the kart's seat.
4. As the camera reaches the kart, the screen fills with warm
   light (a 0.5-second bloom, not a hard cut).
5. The Kingdom Kart game launches. The player is now in the
   SuperTuxKart fork, with their Macksie identity, their friends
   list, their crest, and their Chronicle history already loaded.

**Reveal subtitle (shown during the bloom transition):**
*"Kingdom Kart. Same identity. Different world."*

This is the final beat of the killer demo. The player has walked
from a town square through their home, their music, their
community, their marketplace, and now into a completely different
game — without ever leaving Macksie, without ever seeing a menu,
without ever switching apps.

---

## 9. The Overall Aesthetic

### The palette

All hex values from `art/MACKSIE_SHARED_PALETTE.md`. The Kingdom
world uses the **cooler family** as its base, with the warmer
family reserved for the Garage and intimate interiors.

```
┌──────────────────────────────────────────────────────────┐
│  THE FOUNDATION                                          │
│                                                          │
│  ████  #0b0d0e  --macksie-bg        Night sky, shadows   │
│  ████  #14161a  --macksie-bg-soft   Deep interiors       │
│  ████  #1c1e23  --macksie-surface   Walls, furniture     │
│  ████  #25282e  --macksie-surface-2 Dark wood, iron      │
│  ████  #2f3238  --macksie-surface-3 Stone, metalwork     │
│                                                          │
│  ████  #d49a3c  --macksie-gold       Signage, accents    │
│  ████  #e8b858  --macksie-gold-bright Highlights, fire   │
│  ████  #a07028  --macksie-gold-deep  Aged brass, shadow  │
│                                                          │
│  ████  #f4e8d0  --macksie-parchment  Paper, text, light  │
│  ████  #d8c8a8  --macksie-parch-dim  Aged paper          │
│  ████  #e8dcbf  --macksie-ink        Body text           │
│  ████  #a89878  --macksie-ink-dim    Secondary text      │
│                                                          │
│  ████  #46413a  --macksie-stroke     Borders, mortar     │
│  ████  #2a2620  --macksie-stroke-soft Subtle borders     │
│                                                          │
│  THE WARMER FAMILY (Garage, intimate rooms)              │
│                                                          │
│  ████  #0a0808  --macksie-bg        Warmer dark          │
│  ████  #1a1410  --macksie-surface   Warmer walls         │
│  ████  #c67a3c  --macksie-gold      Warmer accent        │
│  ████  #7a2e2e  --macksie-burgundy  Kart upholstery      │
│                                                          │
│  SEMANTIC                                                │
│                                                          │
│  ████  #7a9e5a  --macksie-ok        Success, accepted    │
│  ████  #b8523a  --macksie-err       Error, blocked       │
└──────────────────────────────────────────────────────────┘
```

### Architecture style

**Half-timber construction** is the dominant style for Crownhollow.
This is the English Tudor / German Fachwerk tradition — structural
timber frames with infill panels. It is medieval without being
fortress-like. It reads as "civilian," "lived-in," "home."

**Stone** is used for foundations, chimneys, well walls, and the
lower portions of buildings. It is dressed stone (smooth, cut
blocks), not rough fieldstone. This keeps the aesthetic clean and
deliberate rather than rustic.

**Roof materials:**
- Dark slate tiles for the Manor and the Herald building.
- Thatched reed for the Harp & Hollow tavern (the only thatched
  roof — it marks the tavern as older, more traditional).
- Corrugated iron for the Garage (the only iron roof — it marks
  the Garage as industrial, different).

**What is NOT used:**
- No log cabin construction.
- No wattle fences or mud walls.
- No Roman columns or arches.
- No Gothic pointed arches (the style is Tudor, not cathedral).
- No East Asian architectural elements (unless a creator adds
  them via Forge).

### Lighting

**Principle:** Every light source in Crownhollow has a visible
origin. There is no ambient fill light that does not come from a
lamp, a window, or the sun. The player should always be able to
look up and see where the light is coming from.

**Light sources:**

| Source | Color temp | Intensity | Where |
|--------|-----------|-----------|-------|
| Sun (late afternoon) | 3200K | High (directional) | Exterior, west |
| Iron lanterns (candle) | 2800K | Low (point, 3m radius) | Building facades, interiors |
| Fireplace | 2200K | Low (flickering point) | Manor main room |
| Stage lanterns | 3000K | Medium (spot) | Harp tavern stage |
| Desk candle | 2600K | Very low (point, 1m) | Chronicle study |
| Garage lanterns | 3400K | Medium (point, 4m) | Garage interior |

**No fantasy lighting:**
- No glowing crystals.
- No magical light sources.
- No colored light (all sources are warm white to amber).
- No volumetric fog or god rays (unless the engine provides them
  naturally from the sun angle — if so, keep them subtle).

### Signage

All signage in Crownhollow follows one rule set:

- **Font:** Cormorant Garamond 600–700, all caps for building
  names, mixed case for notices.
- **Color:** Gold leaf (`--macksie-gold` #d49a3c) on dark oak
  (`--macksie-surface-2` #25282e equivalent).
- **Size:** Building names are 8–12cm tall (in-world). Notices
  are 5–8cm tall. No sign is larger than 30cm in any dimension.
- **Style:** Engraved or painted. No backlit signs. No neon. No
  projected text.
- **Icons:** Minimal line art only. The harp on the tavern sign
  is a single-line harp outline, not a detailed illustration. The
  kart icon on the Garage is a wheel and axle, not a cartoon.

### Sound design

**Layered ambient system:**

| Layer | Content | Volume | Spatial |
|-------|---------|--------|---------|
| Base | Wind through the valley | Low | Global |
| Town | Blacksmith hammer, distant conversations, dog bark | Medium | Positioned in Plaza |
| Interior | Room tone, fire crackle, footstep reverb | Medium | Per-building |
| Music | Jukebox playback (Harp) | Variable | Tavern only, bleeds to Plaza |
| UI | Interaction chimes, confirmation tones | Low | Non-spatial |

**Footsteps:** The player's footsteps change based on surface:
- Cobblestone: sharp, slightly echoey
- Wood plank: hollow, warm
- Packed earth: soft, muted
- Gravel: crunchy, loose

**What is NOT heard:**
- No orchestral soundtrack (unless the player starts Harp).
- No "epic" music swells at dramatic moments.
- No NPC dialogue audio (murmur only, never intelligible).
- No UI sound effects beyond the interaction chime (a single
  warm bell tone, 800Hz fundamental, 200ms decay).

---

## 10. The Anti-Cheese Rules

These are hard prohibitions. A violation of any rule below is a
bug, not a feature.

### Creatures and magic

- **No dragons.** Not flying overhead, not carved into stone, not
  on a sign, not as a pet. A creator may add a dragon via Forge;
  the base world has none.
- **No monsters.** No skeletons, no goblins, no slimes visible in
  Crownhollow. The town is a civilian settlement. Combat zones
  exist outside the demo area.
- **No glowing magic particles.** No sparkles, no floating runes,
  no magical auras. The world is physical and grounded.
- **No fantasy creatures.** No elves, no dwarves, no talking
  animals. NPCs are human. The player character is human.

### Typography and art

- **No fantasy fonts.** No Papyrus, no Blackletter, no "ye olde"
  typefaces. Cormorant Garamond is the display face. Inter is the
  body face. JetBrains Mono is the technical face. Nothing else.
- **No clip-art shields or swords.** Decorative weapons or armor
  must be original 3D models, not stock assets. If a weapon is
  shown, it must be a specific, designed object — not a generic
  "sword icon."
- **No stock textures.** Every texture in Crownhollow is either
  original or properly licensed from the Veloren asset library
  (GPL-compatible). No Unity Asset Store, no TurboSquid.

### NPC behavior

- **No "hail traveler."** NPCs do not greet the player. They do
  not offer quests. They do not have exclamation marks or question
  marks above their heads.
- **No quest markers.** There are no floating arrows, no minimap
  pins, no glowing trails leading the player to the next beat.
  The player navigates by reading signs, observing the layout, and
  exploring. The signpost at the well is the only navigation aid.
- **No level-up animations.** There is no XP, no leveling, no
  skill trees visible in the demo. The Manor does not "upgrade"
  when the player enters.

### UI and presentation

- **No loading screens.** Every transition is seamless. The player
  walks through a door and the interior is already loaded.
- **No modal dialogs that cover the world.** Every UI panel
  (Portrait, Vault, Chronicle, Herald, Faire) is translucent and
  anchored to the side of the screen, leaving the 3D world
  visible behind it.
- **No "coming soon" screens.** Every room the player enters must
  be functional, even if the content is placeholder. A beautiful
  room with a working interface is not "coming soon" — it is
  "here, with sample data."
- **No tutorial popups.** The player is not told what to do. The
  world is designed to be self-explanatory: the signpost points
  the way, the doors are visible, the interact key is the only
  input.

### Emotional tone

- **No forced whimsy.** The world is warm but not cute. It is
  medieval but not cosplay. It is serious enough to feel real,
  warm enough to feel like home.
- **No anachronistic humor.** No "ye olde internet cafe" jokes.
  No signs that reference modern technology by name. The
  connection between the medieval world and the Macksie modules
  is revealed through the interface, not through winking jokes.
- **No darkness for its own sake.** The world is not grimdark.
  There is no blood, no decay, no oppressive atmosphere. The dark
  palette is about elegance, not despair.

---

## 11. Performance Target

### Target hardware

The killer demo must run on a **mid-range Linux desktop** — the
machine Maxwell actually uses:

| Component | Specification |
|-----------|--------------|
| CPU | AMD Ryzen 5 or Intel i5 (6 cores, 2020 or newer) |
| GPU | AMD Radeon RX 6600 or NVIDIA RTX 3060 (8 GB VRAM) |
| RAM | 16 GB |
| Storage | SSD (SATA or NVMe) |
| OS | Fedora 44 (or any modern Linux with Vulkan support) |
| Display | 1920×1080 @ 60 Hz |

### Target frame rate

| Area | Target FPS | Notes |
|------|-----------|-------|
| Crownhollow Plaza | 60 FPS | Outdoor, moderate draw distance |
| Manor interior | 60 FPS | Small space, few draw calls |
| Harp tavern | 60 FPS | Interior, NPC animation |
| Faire marketplace | 55–60 FPS | More objects, stall detail |
| Garage → Kart transition | 45 FPS minimum | Engine switch, brief dip acceptable |

### Optimization notes

- **Draw distance:** 100m in Plaza (buildings occlude beyond). 20m
  in interiors (walls occlude). The world is small by design —
  Crownhollow is a town, not a continent.
- **NPC count:** Maximum 12 NPCs in Plaza at any time. 6 in the
  tavern. Low poly count per NPC (Veloren's existing character
  models are already optimized).
- **Texture budget:** 2 GB VRAM for the entire Crownhollow area.
  Textures are 1024×1024 maximum for building facades, 512×512
  for props. Photo wall textures are loaded on demand at the
  player's actual photo resolution (up to 2048×2048 per photo,
  12 photos maximum = approximately 96 MB of texture memory for
  the photo wall).
- **Lighting:** Baked ambient occlusion for static geometry. Dynamic
  point lights for lanterns and fire only (maximum 8 dynamic
  lights in any scene). No real-time shadows on interior lights —
  only the sun casts shadows, and those are cascaded shadow maps
  at 2048×2048.
- **Audio:** Vorbis-encoded ambient loops, 128 kbps. Maximum 4
  simultaneous audio sources. Harp music streams at 256 kbps
  when playing.

### What ships if performance is tight

If the target frame rate cannot be met on the RX 6600:

1. **First cut:** Reduce NPC count from 12 to 8.
2. **Second cut:** Reduce shadow map resolution from 2048 to 1024.
3. **Third cut:** Disable dynamic lantern shadows (keep sun
   shadows only).
4. **Fourth cut:** Reduce photo wall resolution from 2048 to 1024
   per photo.

The world is small enough and the art direction controlled enough
that these cuts should not be necessary. They are listed as a
contingency, not a plan.

---

## Appendix: Beat-by-beat summary

A quick-reference table for the level designer:

| Beat | Location | Player action | Reveal | Duration |
|------|----------|--------------|--------|----------|
| 3 | Crownhollow Plaza | Spawn, look around | The town is the OS | 30–60s |
| 4 | Manor Road | Walk to Manor gate | Your home | 10s |
| 5 | Manor ground floor | See photo wall | Your real photos, in-world | 20–30s |
| 6 | Manor stairs | Walk upstairs | Intimate spaces | 10s |
| 7 | Vault room | Open chest | Encrypted files | 15–20s |
| 8 | Chronicle study | Open book | Your history | 15–20s |
| 9 | Harp & Hollow | Use jukebox | Music that pays | 30–45s |
| 10 | Plaza (outside) | Walk out | Living world | 10s |
| 11 | Plaza (near well) | See another player | Real people | 10–15s |
| 12 | Portrait panel | Add friend | Macksie friends | 20–30s |
| 13 | Herald board | Read/post notices | Your community board | 20–30s |
| 14 | Faire marketplace | Browse/buy stall items | Lightning commerce | 30–45s |
| 15 | The Garage | Enter kart | Same identity, new game | 15–20s |

**Total estimated walk time:** 4–6 minutes of continuous movement,
plus 2–4 minutes of interaction at each station. Total demo
length: 8–12 minutes. The unedited video target is 10 minutes.

---

*End of world design. Build the demo.*
