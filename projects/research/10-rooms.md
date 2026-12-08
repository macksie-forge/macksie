# 10 · Rooms

## 1. What it is
Live chatrooms: many people in one room, talking as it happens.

## 2. How it works
- Core: `core/src/chatrooms.rs`, `routes/rooms.rs` (`/api/v1/rooms`, `/{topic}/open|close|settings|join|leave|heartbeat|posts|marks|pin|report`).
- Each board (Plaza topic) may carry **one** room with the same name and host.
- State: `chatrooms.json` (0600). **Presence is memory-only** (who is in the room now), pruned by a 60-second sweep; a heartbeat keeps a name standing.
- Text is **ephemeral**: only the last 50 lines are kept for latecomers. A line becomes permanent only by **pinning** to the board, by the host or by enough Rise marks (a threshold constant, `PIN_RISE_THRESHOLD`).
- Reports capture the reported stretch as a Table case (own id base, disjoint from Talk's).
- **Kids' rooms do not exist:** family-class accounts are refused whole, with no record.

## 3. How it looks
- Desktop: `#/rooms` (space 10: "stand in a room, speak, pin a line to its board").
- Porch: homepage tile says "Rooms are being built; they will live in the app", so it is not a door. That is honest and matches the code.

## 4. How it connects
- Rooms hang off Plaza/boards (12), pin into board posts, report into the Table (13), marks are the Table's Ten Marks, and Meetings (16) is the voice/video sibling.

## 5. Honest state
Built partial: Core store and routes plus a desktop face. The porch correctly says it is not public. I did not run a live room or check multi-client delivery (how the room pushes text to others is not something I read).

## 6. Gaps + smallest next step
- Gap: real-time delivery method unverified; Android unverified.
- Smallest step: write the plain delivery description (poll vs push) into the module header so the next reader knows.

## Law check
Ephemeral by default, kids excluded, reports preserve evidence. No ranking.
