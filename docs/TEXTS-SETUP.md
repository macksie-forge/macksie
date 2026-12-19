# Turning on Texts (Telnyx)

Texts in Talk are built and tested. They switch on when the house has a
Telnyx key and a number. Steps (Maxwell's account, Maxwell's hands):

1. In Telnyx: finish the identity check and top up ($10 is enough to start).
   Messaging cannot attach to a number at the Pretrial level.
2. Make a Messaging Profile, attach the 850 number to it.
3. Set the profile's inbound webhook to
   `https://macksie.com/api/v1/sms/telnyx` (the door forwards it home).
4. Copy two things from Telnyx:
   - the API key (Auth > API Keys)
   - the public key for webhooks (Auth > Public Key, base64)
5. Put the API key in a file only the Core reads:
   `~/.config/macksie/telnyx-api-key` (mode 600). Never in git.
6. Add to `~/.config/macksie/core.json`:

```json
"telnyx_numbers": { "+1850XXXXXXX": "maxwell" },
"telnyx_api_key_file": "/home/maxwell/.config/macksie/telnyx-api-key",
"telnyx_public_key": "<the base64 public key>"
```

7. Restart the Core. Talk > Texts shows the number and sends.

Each number belongs to one member. Adding Alyssa later is one more line in
`telnyx_numbers`. Selling cheap numbers to members later reuses the same
map, filled by the Bank instead of by hand.

What the house keeps: the texts, on its own disk (`texts.json`, mode 600).
What leaves: only the words of a text you send, to Telnyx, as any text
must. Inbound webhooks are believed only with Telnyx's Ed25519 signature,
and only within five minutes of their timestamp.
