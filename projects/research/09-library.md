# 09 · Library

## 1. What it is
A free shelf of public-domain books, audio and films that anyone may read, hear and keep.

## 2. How it works
- Public side: `claude-website4-entrance/library.js`, `public/library.html`, `public/museum.html` and `museum.js`; tests `test/library.test.js`, `museum.test.js`, `freeshelf.test.js`. The root README says 85 public-domain works and calls the Museum "a public gallery of found and made things"; the desktop clone's space 9 line says "The Museum is this space's public face".
- Member side: the Core's `library.rs` serves a member's own pictures/files/music shelves (that is Photos/Files). The desktop clone maps space 9 to the same `#/ward/portrait` face as Photos, so there is **no dedicated Library screen** I could find.
- Harp-to-Library: the brief lists Harp → Library as a feed. I found no code for it.
- Open items from the status doc: 1,367 WMA music tracks the apps cannot play (waiting on a founder decision).

## 3. How it looks
- Porch: library and museum pages in the pro.css system (white panels, 1px line borders, purple focus ring). Desktop: no separate screen.

## 4. How it connects
- Photos (7) and Files (32) share its desktop face. Harp (20) and Ivy (11) are the audio/film neighbours. Herald (8) books are separate and member-made.

## 5. Honest state
Public shelf: built and live (porch). Desktop/Android Library: shares another app's face; I'd call it built partial. The '85 works' figure is from the README, not counted by me.

## 6. Gaps + smallest next step
- Gap: no own desktop room; WMA files unplayable.
- Smallest step: add a Library route listing the public shelf in the desktop, fed from the same public API the porch uses.

## Law check
Free, no ads, no tracking seen. Public-domain scope should stay explicit.
