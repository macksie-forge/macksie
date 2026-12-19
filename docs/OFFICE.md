# Office · The Chancery (build plan)

Founder, 2026-12-18: "build our own full featured software for everything
using what you can open source and credit whatever it works with github".

Macksie's own Office app, made from permissively licensed open-source
parts (MIT / Apache-2.0 / BSD / MPL), each named on a Credits page in Dù
and in the repo's `CREDITS.md`, with links to their GitHub projects.

| Part | Built on | License | What it gives |
|---|---|---|---|
| Docs editor | ProseMirror (via Tiptap core) | MIT | rich text, tables, images, comments, suggestions |
| Live editing together | Yjs + y-prosemirror | MIT | many people in one doc, offline merge |
| Sheets engine | Univer (core, sheets, formula) | Apache-2.0 | grid, 400+ formulas, filters, charts |
| Slides | our own editor, drawn with reveal.js for showing | MIT | decks, presenter view |
| Word/Excel/PowerPoint in and out | LibreOffice headless on the home server (`soffice --convert-to`) | MPL-2.0 | .docx .xlsx .pptx .odt .pdf |
| Quick reads of .xlsx in the browser | SheetJS CE | Apache-2.0 | fast import |
| Notes, Lists, Calendar | Macksie Core (planner.rs, calendar.rs) | ours | already built |

**Storage:** every document lives in the person's Vault on the home
server (`office/` folder), counted in their storage. Yjs updates go
through Core's own sync road; nothing goes to a third party.

**Order:**
1. Notes (fast, on planner.rs).
2. Docs, with .docx import and export.
3. Sheets.
4. Slides.
5. Live co-editing across all three.
6. Templates (letter, resume, budget, invoice, slide deck).

**Desktop and phone:** the same web editors run in the desktop app and
the Android app (as the Office store app), and on office.macksie.com.
