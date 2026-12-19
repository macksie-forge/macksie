# Macksie as a family of apps (plan, 2026-12-18)

Maxwell, 2026-12-18: "launch each app separately on the google play
store basically starting with ivy to compete with tiktok... the macksie
main app will be the launcher... how each app will work independently
and also blend together with the entire ecosystem" and "i want to store
all the files on my own home servers if possible".

## The idea in one line

**One account, one home, many apps, all on the butterfly.** The grid of
33 is the backbone of everything: every app is one or more of its hexes,
and the Centre (33) is Heaven and Hell, where moderation lives. Which
spaces become which store app will change as we go (some will merge);
the grid does not.

**One account, one home, many apps.** Every app is a complete app on its
own (install Ivy and nothing else, and Ivy works). Install two and they
join up without asking: same account, same Kin, same storage, shared
Plaza. The **Macksie** app is the launcher: the butterfly of 33 spaces,
your account, your storage, your settings, and a one-tap way to get the
other apps.

## The butterfly is 16 (decided 2026-12-18, revised the same night)

Maxwell: "lets make it 16", then "talk and mail should be the same, du
will basically be your settings, photos needs an independent app and
forge needs its own app... reimagine with round table theming".

The hexes show plain names, so a stranger gets each in five seconds. The
Round Table title shows beneath, in the detail line and the store
listing. Four wings of four, and the Round Table as the body.

| Wing | App | Round Table title | What it is | Folds in |
|---|---|---|---|---|
| **The Court** (people) | Talk | The Great Hall | Messages, calls, rooms, email, your phone number and SMS | Mail, Rooms, Meetings |
| | Plaza | The Village Green | Social feed, circles, going live | Commons, Meet |
| | Market | The Faire | Shops, gifts, trades, the Faire shop | Gifts, Fair |
| | Dù | The Fairy's Glade | Settings, themes, language, account, devices, cameras, kids and teens, invites | Invite, Sentry, Beacon, Wake |
| **The Gallery** (watch, listen, read) | Ivy | The Pageant | Videos: Glimpses, Tales, Sagas, live | |
| | Harp | The Minstrels' Gallery | Music and podcasts | |
| | Herald | The Town Crier | News and the Soapbox | |
| | Library | The Scriptorium | Books, sounds, films | Wall |
| **The Keep** (your things) | Photos | The Portrait Hall | Photos and albums | |
| | Vault | The Strongroom | Files and folders | |
| | Studio | The Workshop | Video and audio editor, filters | Workbench |
| | Office | The Chancery | Docs, Sheets, Slides, Notes, Lists, Calendar | Papers, My Lists |
| **The Lists** (play, money, tools) | Melee | The Tiltyard | Games, the Arcade | Field |
| | Bank | The Treasury | Tips, credits, Bitcoin, the Score | |
| | Forge | The Smithy | App store, build your own | All Apps |
| | Lantern | The Lantern Road | Web, search, maps, directions | Road |
| **Body** | The Round Table | Heaven and Hell | Moderation, reports, appeals, the public record | Table, Centre |

This replaces the "exactly 33 spaces" rule in the handoff.

## The apps

The 33 spaces stay the map. In the store they're grouped into apps
people already understand:

| Store app | Spaces inside | Competes with | Order |
|---|---|---|---|
| **Ivy** | Ivy (11) | TikTok, Reels, Shorts | 1st |
| **Talk** | Talk (1), Rooms (10), Meetings (16), SMS | WhatsApp, Messages | 2nd |
| **Plaza** | Plaza (12), Commons (14), Table (13) | Facebook, X | 3rd |
| **Harp** | Harp (20) | Spotify, Pocket Casts | 4th |
| **Herald** | Herald (8) | Google News, Substack | 5th |
| **Library** | Library (9) | Kindle, Libby | 6th |
| **Vault** | Photos (7), Files (32) | Google Photos, Drive | 7th |
| **Melee** | Melee (3), Field (23) | game launchers | later |
| **Aerial** | live TV (Android TV only) | TV apps | later |
| **Road** | Road (28) | Maps | later |
| **Macksie** | all 33, the Centre (Heaven and Hell), account, storage, settings | the launcher / hub | with Ivy |

Smaller spaces (Gifts, Shops, Fair, Forge, Sentry, Meet, the sensing
three) stay inside the Macksie app until they're big enough for their own.

Package names: `com.macksie.ivy`, `com.macksie.talk`, ... `com.macksie.app`
for the hub. Each app has its own store page and icon: that space's line
icon on the purple hexagon. All are signed with **one** release key,
which is what lets them trust each other (below).

## How each app stands alone

- **Opens with no sign-up.** First launch makes a private, device-only
  troll, like today's desktop and the android1 lane. You can watch,
  read and listen straight away.
- **Keep to save.** "Keep" adds a name and password, making a saved
  account. Posting publicly (an Ivy video, a Plaza post) needs a saved
  account, so moderation has someone to talk to.
- **Everything the app needs is inside it:** its own player, camera,
  editor, settings and Tidings. It never says "install Macksie to
  continue".
- **Works without the hub installed.** The shared pieces (sign-in, Kin
  picker, storage meter, share sheet) are built into every app as a
  library, not borrowed from another app at run time.

## How they blend

1. **One account across apps.** Every app includes the same
   `macksie-account` module and an Android account type `com.macksie`.
   - Android lets only one app own that type, so the first Macksie app
     installed holds it. The others read it through a
     **signature-level permission**: only apps signed with our key can
     read it.
   - Result: sign in once and every Macksie app is signed in. Sign out
     in one and all sign out.
   - Fallback: a small ContentProvider behind the same permission gives
     "Continue as maxwell" in one tap.
2. **Links open the right app.** `macksie.com/ivy/v/<id>`,
   `macksie.com/plaza/p/<id>` and the rest are Android App Links. With
   Ivy installed, an Ivy link opens Ivy; without it, the web page opens
   with an "Open in Ivy" button. The website already uses the same
   addresses (`ivy.macksie.com` redirects to the same thing).
3. **Share to Plaza, everywhere.** Each app has Share to Plaza (built on
   the desktop today):
   - If Plaza is installed, it opens Plaza's composer with the thing
     attached, through an explicit intent
     `com.macksie.action.SHARE_TO_PLAZA`.
   - If it isn't, the post is made from inside the current app with the
     same small composer (the Square roads in Core).
   - Ordinary Android sharing works too: share a TikTok link into Ivy or
     Plaza.
4. **One Kin list.** Your Kin and circles live on your home server.
   Every app reads the same list, so a circle made in Plaza is the same
   circle in Talk and Ivy.
5. **One storage meter.** Every account has one quota across all apps:
   1 GB free, more for the Round Table. Each app shows how much it
   uses; the hub shows the whole picture and what to clear.
6. **One Tidings.** Notifications from all apps arrive as Tidings. With
   the hub installed it gathers them in one place; without it, each app
   shows its own.
   - Pushes are **wake-up only**: the ping says "something new", and the
     app fetches the content from your server. Google sees no message
     text, names or pictures.
   - Phase 2: UnifiedPush for people who run without Google.
7. **One wallet (when you decide on credits).** Credits live in the
   account, not in an app, so one balance works in Ivy tips, Harp, the
   Faire shop and Library sales. Bought on the web or in the hub; see
   "Decisions" for the Play Store billing rule.
8. **One look.** The same design tokens, dark and light, the Xu mark,
   line icons, controller and D-pad focus. Each app feels like a room
   in the same house.
9. **The hub launches, it doesn't trap.** On the butterfly, a space whose
   app is installed opens that app. One whose app isn't installed opens
   inside the hub, with a quiet "Get the Ivy app" for those who want it.

## Where the files live: your home servers

You asked for every file at home. That works, with two helpers.

- **Home (the originals).** megadesk, minidesk and bigtop are *Macksie
  Home*. Every original (videos, photos, songs, books, mail, posts) is
  stored there.
  - Each file is on **two** home machines, so one dying loses nothing.
  - An encrypted copy goes off-site. It can't be read without your key.
- **The door (OVH, already running).** It holds no originals. It does
  TLS, the Cloudflare tunnel, sign-in checks and relaying, plus a
  **cache** of small things people view constantly (thumbnails,
  previews). The cache can be thrown away at any time; the 2026-12-18
  disk-full night proved why it must be capped.
- **A video cache (needed for Ivy at scale).** Home internet upload is
  the limit: about 20 to 40 Mbit/s on cable, and one 1080p stream is
  about 5. Home alone serves roughly 5 to 8 people watching at once.
  For Ivy to grow, popular videos need a cache near viewers:
  - Option A, Cloudflare in front of the door. It's free, but Cloudflare
    can limit plain-plan sites that mostly serve video. Fine to start;
    risky at TikTok scale.
  - Option B, a cheap high-bandwidth cache server (unmetered OVH or
    Hetzner, about $10 to $40 a month). It keeps copies of *popular*
    segments only, deletes them when they cool off, and gets every
    original from home.
- **Uploads.** A phone uploads to the door in resumable chunks. The door
  passes them straight home and keeps nothing. Home makes the
  playable versions (ffmpeg to HLS at 360p, 720p and 1080p, plus a
  thumbnail and captions).
- **Growing.** `/mnt/STORAGE` is 97% full today. Ivy needs new disks
  before launch: a home NAS or more drives in minidesk/bigtop. The quota
  system means a growing crowd can't outgrow the disks by surprise:
  free accounts are capped, and the hub shows the house's free space.

## Ivy first: exactly what ships

**Watching (no sign-in needed)**
- A full-screen vertical feed with swipe up/down, sound on, and loops.
- Three feeds you can always see and switch: **For you**, **Following**,
  **Newest**.
  - "For you" is explained, not secret: today's most-risen videos, from
    topics you picked, plus creators your Kin follow. A "Why am I seeing
    this?" on each video says which.
  - Nothing is ranked by watch-time tricks.
- Rise (like), comments, share (Plaza, link, other apps), follow, the
  creator's page, captions on or off.

**Making (saved account)**
- Record in the app, or pick from the gallery.
- Trim, then add a caption, a topic and a sound (sounds come from
  Harp's free shelf and your own songs).
- Choose who sees it: Everyone, Kin, a circle, or only me (the same
  choices as the Plaza).
- Drafts are kept on the phone until posted.

**Safety (required by Google Play for user content)**
- Report any video or comment, and block any account.
- Reports go to the Table; held content is shown only to its maker.
- 13+ with an age gate; family accounts (kids) only see Kin and
  family-safe topics.
- Terms and community rules inside the app.
- Delete your account in the app and on the web (a Play rule).

**Behind it (Core, mostly built)**
- Already on the Core: videos, the latest and following feeds, follows,
  creators, the Ten Marks, comments, captions.
- To add:
  - an HLS transcoder job on home
  - resumable chunk upload through the door
  - the "For you" road with its "why" reasons
  - thumbnails served from the door cache
  - App Links files on macksie.com

**Android build**
- Lives in the app-android tree, made into modules:
  - `:shared:design` (tokens, icons, Xu)
  - `:shared:account` (troll, Keep, sign-in, the account type)
  - `:shared:client` (Core roads)
  - `:shared:player` (Media3 ExoPlayer with HLS and preloading the next
    video)
  - `:shared:share` (Share to Plaza)
  - `:apps:ivy`
  - `:apps:hub` (the current app becomes the hub)
- Ivy reuses the TV lane's Ivy face and the phone's Ivy room as its
  start.

**The Play Store steps (in order)**
1. A Google Play developer account ($25, one time).
2. Play App Signing with our one release key.
3. The listing: name, icon, screenshots, short and long text, privacy
   policy at macksie.com/privacy, the data safety form, the content
   rating questionnaire, and the user-content declarations.
4. **Closed test.** New personal developer accounts must run a closed
   test with at least 12 testers for 14 days before going public.
5. Open to everyone.

## Order after Ivy

Ivy (with the hub), then Talk (SMS goes live with the Telnyx step), then
Plaza, Harp, Herald, Library and Vault. Each new app is mostly a
new `:apps:*` module on the shared modules, so each is faster than the
last. Android TV and Wear OS get the same apps as extra screens, not
separate code.

## The look: purple butterflies, and Dù

Maxwell, 2026-12-18: "everything will be themed with purple butterflies,
mostly subtle but du will be a thing somehow. make it dope as fuck".

**Butterflies, subtle.** The butterfly is the signature. It's never
clip-art and never loud.
- **App icons.** Each app's icon is its space's line icon set in one wing
  of a geometric purple butterfly. Side by side on a phone, the Macksie
  apps read as one swarm.
- **Loading.** No spinner. Two thin wings open and close (240 ms), the
  same mark as Xu.
- **Pull to refresh.** A butterfly lifts off the top edge as you pull,
  and flies away when the refresh lands.
- **Backgrounds.** A faint wing pattern at about 3% opacity behind dark
  screens, drawn from the 33-hex grid. It only shows if you look for it.
- **Moments.**
  - Your first post, a milestone, or a Rise you gave: a single small
    butterfly flutters off the button. It happens once, never in a loop,
    and is off when "reduce motion" is on.
  - In Ivy, a double-tap Rise bursts into three tiny butterflies instead
    of a heart. That's Ivy's signature, the way the heart is TikTok's.
- **Sound (optional).** A soft wing-flutter on send in Talk and on post
  in Plaza. Off by default.

**Dù, the Macksie Fairy.** Space 22 is Dù's home. In the apps, Dù is the
companion who turns up in the right places, a little cheeky, medieval at
the edges:
- **The guide.** First launch of any app is Dù, in three short screens:
  "This is yours. Nobody's watching. Keep it when you like." Dù appears
  again only when asked (tap the fairy in Settings).
- **Empty states.** Nothing in your feed, inbox or shelf: Dù with one line
  in her voice, never a sad cloud.
- **Errors.** When something breaks, Dù says it plainly and offers the fix
  ("The house is asleep. I knocked; try again in a minute.").
- **The helper.** The Ask box in every app (search, "how do I...") is
  Dù's: plain search over Macksie's own help pages. **No AI anywhere in
  Macksie** (founder 2026-12-18).
- **Easter eggs (medieval).** Shake the phone on the butterfly home and
  Dù scatters the hexagons, then lets them settle. Type "Hail Dù" in
  Talk for a small fairy-dust reply. On your Macksie anniversary she
  brings a gift. Each egg is found, never announced.
- **Look.** Dù is drawn in the same thin purple lines as the butterfly,
  with a soft lilac glow (#B391F0) and no teal. One character
  sheet, used everywhere: icons, stickers in Talk, Ivy's first-video
  badge, the TV screensaver (Dù slowly drifting across the 33 hexes).
- **Stickers and reactions.** A free Dù sticker pack in Talk and Plaza.
  The first set of reactions is Dù's moods.

All of it runs on the shared `:shared:design` module (and its web twin,
the CSS tokens), so every app gets the same butterflies and the same Dù
at the same moment.

## The Centre: Heaven and Hell (moderation)

Everything is public and open. To start, **Maxwell and Alyssa are the
Round Table**: the two moderators.

- **Where it lives.** The Centre hex (33), in the Macksie hub and on the
  desktop. Every app's report button lands here. It's one queue for
  Ivy, Plaza, Talk rooms, Harp, Herald and Library.
- **Heaven.** Members in good standing, and the Round Table: knights and
  dames by invite, who get the extras (phone number, more storage,
  moderation seats).
- **Hell.** Trolls and the demoted. Their posts are *held*: kept, shown
  to their maker, and hidden from everyone else until the Table looks.
  Nothing is deleted on a hunch, and nobody is shadowbanned: a maker
  always sees that a post is held and why, and can appeal.
- **The tools (built in Core today).** Hold, release, warn, demote to
  troll, lift back, and appeals with a public record of every decision
  (Table, space 13).
- **Two people can't watch the world.** The first line is automatic:
  - known-bad picture and video matching (hash lists)
  - a slow-down on brand-new accounts (their first posts wait a moment
    for the Table)
  - word filters each person can set for their own feeds
  - "3 reports from different saved accounts holds it until a
    moderator looks"
- **Growing the Table.** Seats open as Macksie grows: one Round Table
  seat for about every 1,000 active people. Seats are filled by invite
  from good-standing members, starting with the founding members.
- **The legal floor (before Ivy goes public).**
  - In the US, child sexual abuse material found on the service must be
    reported to NCMEC. Hash matching plus a report path covers it.
  - Register a DMCA agent (US Copyright Office, $6) so takedown notices
    have somewhere to go, and keep the user-content safe harbor.
  - Terms and community rules, linked from every app.

## Desktop and MacksieOS: the same family

- **The desktop is a family of apps too.** The Macksie desktop app stays
  the butterfly hub. Each store app also gets its own desktop app:
  Ivy, Talk, Plaza, Harp, Herald, Library, Vault and Melee, each with
  its own icon and window in the taskbar.
  - They're one program started as `macksie --app ivy`. Each opens its
    own window on that space, sharing the same sign-in and Core.
  - Install puts all of them in the app menu; you pin the ones you use.
- **MacksieOS.** The operating system ships Core running at boot plus
  every app as its own entry in the OS menu, all talking to the local
  Core. The desktop (the butterfly) is the home screen. Each app also
  works alone, exactly as on Android.
- **Same rules everywhere.** One account, Share to Plaza, Kin, Tidings,
  storage, and the Centre's moderation, on phone, TV, watch, desktop
  and OS.

## Marketing: how Macksie gets popular

**The one-line pitch.** *The internet that's yours.* Free, no ads, no
secret algorithm, your files on your own home server, and nobody
watching.

**The wedge is Ivy, aimed at creators.** People follow creators, so win
the creators. Ivy's promises:
1. **Your audience is yours.** Followers, videos and comments export in
   one tap, and every creator has an open feed address. Leaving is easy,
   which is why people stay.
2. **No shadowbans.** If a video is held, you see that it's held and
   why, and you can appeal in public.
3. **"For you" explains itself.** Every video can answer "Why am I seeing
   this?"
4. **Tips go to the maker.** The three-butterfly Rise is free. Tips
   (when credits switch on) go to creators, with Macksie taking only
   what it costs to run.

**Built-in loops (every share is an ad):**
- **Shared Ivy links play on the web for anyone,** with no app and no
  sign-in. They end with a short butterfly card: "Made on Ivy. Open in
  Ivy."
- **Cross-posting.** Export a clip with a small Ivy butterfly mark for
  TikTok, Reels and Shorts. Creators post everywhere, and the curious
  come home to Ivy.
- **Share to Plaza** from every app, so one app fills the others.
- **Invites (space 6).** Every saved account gets invites to hand out.
  The first **10,000 founding members** get the founding perks already
  planned (royalties, a path to a moderation seat). Scarcity plus
  ownership is the hook.
- **Dù stickers and reactions** travel in Talk and Plaza, and people ask
  where they're from.

**Launch moves:**
- **The First 33.** Recruit 33 founding creators, one per hex of the
  butterfly. Each gets their hex on the launch page, a founding badge
  and early Round Table consideration.
- **#Butterfly33.** 33 days, 33 challenges, one per space ("Day 9:
  read us one page from the Library").
- **The YouTube series** (your idea on file): a daughter secretly builds
  Macksie to sell her plush, with AI avatar filters hiding faces. Each
  episode shows a real feature, and each ends with the Ivy and Macksie
  links.
- **The Dù plush.** Sold on the Faire shop (print on demand, cards
  taken). Merch people show off is marketing they pay for.
- **The privacy crowd:** Show HN ("a social network that runs on my
  home server"), r/selfhosted, r/privacy, Product Hunt and privacy
  podcasts. They're early, loud adopters and they bring developers to
  the Forge.
- **Easter eggs** (medieval, and Dù's tricks) give people things to
  discover and post about.

**What to watch.** Watching starts per day, posts per creator per week,
shares that come back as new installs, day-7 retention, and Table
queue time (it has to stay fast with two moderators).

**In order:**
1. Closed test: friends and family as the 12 required testers.
2. The First 33 creators seeded.
3. Public Ivy launch on the Play Store and the web, with the first
   YouTube episode.
4. #Butterfly33 starts.
5. Talk and Plaza follow about 4 to 6 weeks apart, each launched to the
   Ivy crowd first.

## Money, the Score, and members as owners

Maxwell, 2026-12-18: "one app could get popular leading to the whole
ecosystem getting popular... maybe we'll sell phone numbers for cheap...
i do want to make some money and maybe try to use real currency but also
everybody gets a score throughout the ecosystem that will eventually have
profit sharing... i want the users to be owners based on their score.
scores can go up and down".

**Any app can be the door.** Each app is complete alone, and each quietly
shows the others: Share to Plaza, "Get the Talk app" when you tap a Kin's
name, Ivy sounds coming from Harp. Whichever app gets popular first pulls
people into the rest. Plaza is its own social app *and* the place every
app shares into. Talk is its own messenger *and* the phone line for all
of them.

**How Macksie makes money (real currency, simple, honest):**
| What | Who pays | Notes |
|---|---|---|
| Phone numbers in Talk | anyone who wants one | A real number for calls and texts, sold cheap (cost plus a little, e.g. $2 to $3 a month; Telnyx costs about $1). The Round Table gets one included. |
| More storage | anyone over the free 1 GB | Cost plus a little, like the business plan says ("heavy near cost"). |
| Credits | anyone | Bought with a card on the web. Used for tips, Library books, Harp releases, Faire goods. Makers cash out; Macksie keeps a small, posted cut. |
| The Faire shop | buyers | Print-on-demand shirts and the Dù plush. Physical goods, so cards work even inside the Android apps. |
| Dame Studio | studios | Separate, paid (already decided). |

Nothing about watching, reading, talking or posting ever costs money. No
ads, ever.

**The Score: one number across every app.** Everybody has a Score.
- **It goes up** for things that make Macksie better:
  - posting things people Rise and keep
  - bringing in people who stay (not just sign-ups)
  - helpful reports the Table agrees with
  - answering in Plaza
  - making a Harp show, a book or a game
  - keeping your account in good standing
- **It goes down** for:
  - reports the Table upholds
  - spam
  - held posts
  - invited accounts that turn out to be bad
  - going quiet for a long time (slowly, never below what you earned
    as a founder)
- **Everyone can see how it's made.** Your Score page lists every gain
  and loss with the reason. There are no hidden factors, matching "For
  you".
- **It's per person, not per app,** so being great at Ivy counts in Plaza.
- **What it does now:** a badge level on your hex, who gets invites, and
  who's offered Round Table seats.
- **What it does later:** the profit share.

**Members as owners: the profit share.** Each quarter, a posted part of
Macksie's profit (say 50%) goes to members in proportion to their Score.
The founding 10,000 get a floor. This is the "crazy awesome" part, and
it's also the part with real legal weight:
- **The risk.** Paying people a share of profits because of their part in
  a company can count as selling *securities* in the US (and
  elsewhere), which brings SEC rules. A Score that's earned by work,
  can't be bought, and can't be traded is much safer than anything
  bought. Calling it "rewards for contribution" rather than "ownership"
  also matters.
- **The safer routes, to pick from with a lawyer before any money
  moves:**
  - a **co-operative** (members legally own it, one way platforms like
    Stocksy work)
  - **contributor rewards** paid like royalties for content and
    moderation work (taxed as income; Macksie sends 1099s)
  - **Reg CF / Reg A+** later, if members should own real shares
- **Until then.** The Score is built and shown now. A "Founders' Pot"
  ledger records what each quarter *would* pay, publicly, so the promise
  is visible from day one. Money moves only after the legal shape is
  chosen.

## Decisions only Maxwell can make

1. **Play developer account.**
   - Personal is fastest, but needs the 12-tester, 14-day closed test.
   - Organization (a business name) needs a D-U-N-S number and skips
     that test.
2. **Disks for home.** How much to buy, and NAS or drives in the
   existing machines.
3. **The video cache.** Start on Cloudflare (free, risky at scale), or
   rent a cache server once Ivy has viewers.
4. **Pushes.** The Android app already wakes through your own ntfy
   server (wake.macksie.com), with no Google in the path. That stays the
   default. Google push (wake-up only, no content) is an optional
   backup for phones that kill background apps.
5. **The profit share's legal shape** (co-op, contributor royalties, or
   shares later). This needs a lawyer before any money moves; the Score
   and the public "would pay" ledger can be built now.
6. **Phone number price.** For example $2 or $3 a month.
7. **Credits on Android.** Google requires Play Billing (15 to 30% fee)
   for digital credits bought inside an app. Credits bought on the web
   are allowed, but the app can't link to the web purchase in most
   countries. Selling *physical* T-shirts from the Faire is outside
   that rule.
8. **Starting moderators.** You and Alyssa as the Round Table (decided
   2026-12-18). No bot ever acts as Alyssa's account.
9. **App names.** Is "Ivy" free to use on the store? (Many apps are
   already called Ivy. "Ivy by Macksie" is the safe listing name.)
