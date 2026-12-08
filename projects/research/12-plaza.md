# 12 · Plaza

## 1. What it is
The town square: public posts and topics anyone can read, with the best work picked by the moderators.

## 2. How it works
- Core: `core/src/plaza.rs`, `routes/plaza.rs` (`/api/v1/plaza/topics`), boards `routes/boards.rs` (`/api/v1/boards`, `/{topic_id}`, `/place`), seeds `routes/seeds.rs`, comments `routes/comments.rs`.
- Topics are founded and ruled by whoever creates them. Posts are signed (protocol v2; v3 adds replies). Post body limit 16 KB. A "troll flag" is distinct from a downvote.
- The module is deliberately narrow: signed data and file persistence only, no ranking, no moderation actions. The house posts as "the Plaza publisher" or as the member it serves (`PLAZA_AUTHOR_WORDS`).
- The picture wall: a Photos picture marked published appears here, EXIF-stripped (`library.rs`, `/api/v1/library/plaza`).
- Moderation lives at the Table (13). A demoted member's posts are held until placed.

## 3. How it looks
- Desktop: `#/ward/plaza` ("topics and sealed work"). Porch: `public/plaza.html` with `<h1>The Plaza</h1>` and the pinned plain sentence; boards at `boards.html`.

## 4. How it connects
- Fed by: Photos (wall), Rooms (pinned lines become posts), Joining (first comment), Commons (place boards).
- Feeds: Sanctuary-style filtering (a private view over Plaza posts), Chronicle.

## 5. Honest state
Built and live (Core + porch + desktop). Beyond the signed store, I confirmed route names but did not read the post/vote handlers.

## 6. Gaps + smallest next step
- Gap: pagination, rate limits and mute/block were listed as needed in the plan doc; I did not verify whether they landed.
- Smallest step: confirm and test the post-list pagination.

## Law check
**Flag: "No kings".** `plaza.rs` line 2 describes each topic's founder as "their own King/Queen", and the topic-founder 'host' pattern recurs (Rooms). The charter says no kings; the words should be steward or host, in the module and anywhere members see them. The desktop already says "steward" for chapters (`places.rs`).
