# 02 · Mail

## 1. What it is
Your own Macksie email address and mailbox, read and sent from inside the app.

## 2. How it works
- Core: `core/src/mail.rs`, `core/src/routes/mail.rs` (`/api/v1/mail`, `/mail/read`, `/mail/send`).
- The Core holds **no letters**. Mail lives on the kingdom's server `mail.macksie.com` (Postfix + Dovecot, live since 2026-11-28 per the header). The Core stores one mail password per member in `mail-credentials.json` (0600), set only by the founder CLI `macksie-core mail set <name>` (password from stdin).
- It speaks IMAP over TLS (993) to read and SMTP submission (587, STARTTLS) to send, with a small hand-written client. Errors are plain words. A member with no key stored gets "mail is not set", never fake data.
- Routes never return the password. Trolls (the lesser account class) hold no mail; that class does not exist in the Core yet.
- DKIM: the website tree has `dkim.js` (not read).

## 3. How it looks
- Desktop: `#/mail` (space 2). Porch: "Members only: Mail lives in the app", so not a door.
- I did not open the Mail screen's styling. Tokens are the shared palette. Android not checked.

## 4. How it connects
- Fed by: accounts (identity), the founder's mail-set step.
- Feeds: Notifications. Invite (6) codes may go out by mail (not verified).
- It is the one app whose data lives off the member's machine (on the kingdom's mail server). That cuts against "your data stays yours" and should be said plainly on its face.

## 5. Honest state
Built; live only for members the founder has set a mail key for. Credentials are a manual founder step, so it is not self-serve. I read the module, not a live mailbox.

## 6. Gaps + smallest next step
- Gap: no self-serve mailbox creation; no own-key or export story.
- Smallest step: add a member-visible line on the Mail screen saying where the letters are stored, and document the export path (IMAP) in plain words.

## Law check
No ads or tracking found. The data-residency point above is the one to watch.
