# DESIGN — the Macksie visual system

## THE PROFESSIONAL SYSTEM (run #14, 2026-12-06) — CURRENT, supersedes the Garden below as the visual system

*The founder's order: "I don't like how the text boxes look, I don't
like a lot of the colors, everything looks cheesy and childlike —
make it look professional." The butterfly grid stays, Via Lactea
stays, Xu stays; every word from runs #12/#13 stays. What changes is
the dress, and it lives in ONE shared stylesheet — `public/pro.css` —
which every entrance page loads last. This is the design source the
desktop and Android surfaces copy.*

- Colors: background #FAFAF7; panel #FFFFFF; ink #1D2521; muted
  #5C6862; border #D8DED9 (input border #C6CFC8); accent (primary
  buttons, links, focus) deep violet #5E2B97, white text on it; brass
  #9A7B24 ONLY for tiny butterfly/Xu marks; danger/error #B3261E;
  success #1E7B34. Dark surfaces: bg #0F1412, panel #171E1A, ink
  #E9EDEA, muted #9AA79E, line #2A332D, accent #B391F0 (tokens under
  `:root[data-theme="dark"]` in pro.css).
- NO gradients anywhere. NO pastel/candy fills. Badges are white
  panels with a 1px line border and ink text.
- Type: system-ui stack; page titles 24px/600; section heads
  16px/600; body 15px at line-height 1.55; small text 13px.
- Inputs: white background, 1px solid #C6CFC8 border, 6px radius,
  padding 10px 12px, font-size 15px (16px on small screens), label
  above (13px, 600, ink), hint below (13px, muted), focus = accent
  border + 0 0 0 3px rgba(94,43,151,.22) ring, error = red border +
  red 13px message below. Placeholders #8A958D.
- Buttons: primary = accent fill, white text, 6px radius, 10px 18px
  padding, weight 600; secondary = white, 1px line border, ink text.
- Cards/panels: white, 1px line border, 10px radius, shadow
  0 1px 2px rgba(20,30,25,.05).
- Butterfly grid: same structure, names, words, Xu — tiles are flat
  white panels with line borders, ink titles, muted one-line
  descriptions; the accent is reserved for the centre marker and the
  current state.
- The Dark Side's red marking for explicit content is a shipped
  safety gate — red keeps that meaning there.

*The Midnight Garden material below is kept as history.*

# DESIGN — the Macksie visual system (the Midnight Garden, 2026-12-01)

*Two founder orders, one morning. The clarity verdict (~07:34):
"The entire site's getting there but it's all confusing and I don't
think anybody will understand it" — and on the door game: "it's too
confusing and I don't know how to exit but it's close. Can you make
it make more sense? You might need to add some language. It was
stupid to think we could do the whole thing with no language." Then
the butterfly order (~07:35): "completely redesign everything again
and make it look cooler, more fancy, pretty — butterflies,
butterflies, lots of butterflies, but not too many butterflies."*

*So: the no-language idea is RETIRED — plain words everywhere a
stranger needs them (see "The clarity law" below) — and the minimal
mint-on-near-black system of 2026-11-30 is superseded as the visual
identity, a day after it shipped. What replaces it is the Midnight
Garden: rich, fancy, pretty, butterfly-forward — and NEW, not the
retired golden lattice come back. The content canon is untouched:
the 33 (THIRTY-THREE.md), the centre = Heaven and Hell, the Charter
verbatim, the Scroll consent sentence byte-verbatim, melee.html
byte-locked.*

## One system, every surface (founder's order, 2026-12-01 ~08:55)

"I want the desktop app, the Android app, and the website to all
look basically the same." This file is the ONE design system for
all three surfaces — the website is its reference implementation.
The apps converge to these same tokens, this same butterfly motif
at this same density, this same typography, and this same
labelled-control language (every control in words, on every
surface). Platform differences are size and navigation only —
never a different look. DESIGN-APP.md carries the convergence note
for the app side; when the two files ever disagree, this file
rules and the app theme re-converges at its token layer.

## The idea

A midnight garden. A deep blue ground at dusk; jewel-bright
butterflies carry the colour — wings in a sky → iris → rose → peach
gradient; elegant serif display type over clean Inter text; rooms
dressed as soft surface cards with hairline borders. Modern and
clean underneath, fancy on top. The butterfly is no longer just the
mark: it is the motif of the whole place — at every title, on the
dividers, in the buttons' gradient — at a tasteful density, never a
swarm.

## Palette

| Token | Value | Use |
|---|---|---|
| `--bg` | `#FAFAF7` | the midnight ground, everywhere |
| `--surface` | `#FFFFFF` | cards, panels, inputs |
| `--surface2` | `#FFFFFF` | raised surface, hover |
| `--line` | `#D8DED9` | borders, hairlines |
| `--ink` | `#1D2521` | primary text |
| `--dim` | `#5C6862` | secondary text |
| `--faint` | `#5C6862` | labels, quiet text |
| `--gold` (the accent handle) | `#5E2B97` iris | links, focus, lit states, sigils |
| `--gold2` | `#5E2B97` | accent at reading brightness |
| `--err` | `#B3261E` | error words and marks |
| Wing gradient | `#5E2B97` | butterfly wings, primary buttons, the centre ring, featured borders |

Sky `#9A7B24` · iris `#5E2B97` · rose `#9A7B24` · peach `#9A7B24` —
the gradient's stops are art colours; the iris alone is the working
accent. Gold is still gone (the token kept its old NAME, `--gold`,
so every legacy handle works; its value is iris now). The ground
wears two soft radial glows — violet at the top, rose at the
bottom, never above 8% opacity. No starfield, no lattice, no
tracery: those were the old artwork's furniture and they stay
retired.

How the system is applied: each page keeps its own style block and
legacy token handles; the garden stands as ONE override block at
the end of the page's `<style>` (marked `Midnight Garden`), which
re-points the values and adds the new dress. The tests pin that the
override stands after the old root on every served room.

## Type

- **Display: system-ui** (system serif — no external font calls
  anywhere) for page titles and hero words. One word of a hero
  title may carry the wing gradient as text (`.grad`).
- **Body/UI: Inter** for everything else (self-hosted variable
  font, `/assets/inter-latin.woff2`, weights 100–900), system stack
  as fallback.
- Numbers, codes, tallies: monospace, as before.

## The butterfly system

One canonical butterfly (an inline SVG, four gradient wings, a dark
body) with one `wingGrad` defs block per page. Where it stands:

- **Every page:** one butterfly (28–44px) beside or above the title.
- **Dividers:** `.bfly-rule` — a hairline, an 18px butterfly, a
  hairline — at most twice per page.
- **The porch hero:** a cluster of exactly three butterflies at
  varied sizes and opacity around the mark, gently fluttering; the
  33-grid's lit cells take a soft iris tint and the centre disc's
  ring takes the wing gradient.
- **Buttons:** the primary action on every page is a wing-gradient
  pill with dark text (`#FFFFFF`); secondary actions are
  transparent pills with a hairline border.
- **The favicon** is the gradient butterfly on the midnight tile.
- **The Charter's seal** is a wing-gradient disc; its text is
  verbatim and untouched, as always.

Density law — "lots, but not too many": the base dress above is the
whole allowance. No page adds decorative butterflies beyond it;
nothing is animated except the porch hero's flutter and hover
states; every decorative butterfly is `aria-hidden` and
pointer-events-none. All art is SVG/CSS — no new image files, no
external requests, so phones stay fast.

## Shape and surface

- Cards and panels: `--surface` fill, 1px `--line` border, radius
  16–20px. A featured card may use the gradient-border treatment
  (surface fill inside a wing-gradient border).
- Inputs radius 12px; buttons 999px. Focus is a 2px iris outline.
- Headers left-aligned: kicker, page name, one plain sentence —
  the presentation law, now in serif display type.

## Motion

- Hovers and states: 160–240ms, `cubic-bezier(.22,.61,.21,1)`.
- The porch butterflies flutter: a 6s ease-in-out alternate sway
  (`@keyframes flutter`).
- The wake cascade and Dù's flight keep their timing and meaning.
- `prefers-reduced-motion` stills everything.

## The clarity law (2026-12-01, binding beside the look)

- The porch's first screen says what Macksie is, what a visitor
  can DO here, and where to start ("Start here"), and a "How this
  works" section explains the place in plain sentences.
- Every public page says, in plain words: what it is, what you can
  do there, and where to go next. Every control is labelled in
  words — no symbol-only buttons or links anywhere; signs ride
  BESIDE words, as decoration and names only.
- The door game stands at /game ("The Door Game"): plain
  instructions before the game, the chapter signs translated, and
  a sticky bar above the game with a labelled "Leave the game"
  link that is visible at every point. The game itself
  (melee.html) is byte-locked and unedited — the words live around
  it. The page also says honestly that the password and the app
  download are not joined to the game yet.
- Honest empty states say what will stand there and why it is
  empty. Lore may follow the plain explanation, never replace it.

## Rules that did not change

The five-language dictionaries (the new plain words ride the same
stone, key `porch-lang-v1`), the Charter verbatim and never
translated, the Scroll consent sentence byte-verbatim and never
translated, melee.html byte-locked (sha256 e19fd811…), and no
public copy that implies the place was built by AI.
