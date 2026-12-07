import { useId, useState } from "react";
import {
  listHeldThreadComments,
  listThreadComments,
  placeThreadComment,
  postThreadComment,
} from "../api/comments";
import "../styles/ThreadComments.css";
import XuEmpty from "./XuEmpty";

/* The shared comment panel (Run #10, Lane C2): one panel for
 * every surface the Core grew comment roads for — the thread
 * in the order the words were spoken, a labelled box to add a
 * word, and, for the target's owner alone, the held comments
 * with the release valve. The Core answers the held list only
 * to the owner, so the panel asks for it and shows the valve
 * only when the Core answers. An empty box is refused in
 * plain words, never silence. */
export default function ThreadComments({ surface, first, second = "" }) {
  const [open, setOpen] = useState(false);
  const [comments, setComments] = useState(null);
  const [held, setHeld] = useState(null);
  const [draft, setDraft] = useState("");
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);
  const boxId = useId();

  async function load() {
    try {
      setComments(await listThreadComments(surface, first, second));
    } catch (error) {
      setComments([]);
      setNote(error.message);
    }
    setHeld(await listHeldThreadComments(surface, first, second));
  }

  async function toggle() {
    const next = !open;
    setOpen(next);
    if (next && comments === null) await load();
  }

  async function post(event) {
    event.preventDefault();
    if (busy) return;
    if (!draft.trim()) {
      setNote("Write a comment first — the comment box is empty.");
      return;
    }
    setBusy(true);
    setNote("");
    try {
      const spoken = await postThreadComment(surface, first, second, draft, null);
      setComments((current) => [...(current || []), spoken]);
      setDraft("");
      setNote("Your comment stands.");
    } catch (error) {
      setNote(error.message);
    } finally {
      setBusy(false);
    }
  }

  async function place(comment, placeIt) {
    if (busy) return;
    setBusy(true);
    setNote("");
    try {
      const placed = await placeThreadComment(surface, first, second, comment.comment_id, placeIt);
      setHeld((current) => (current || []).filter((entry) => entry.comment_id !== comment.comment_id));
      if (placeIt) setComments((current) => [...(current || []), placed]);
      setNote(placeIt ? "Released — the comment now stands for every reader." : "Refused — the comment is gone.");
    } catch (error) {
      setNote(error.message);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="thread-comments">
      <button type="button" className="thread-comments__toggle" onClick={toggle}>
        {open ? "Hide comments" : "Comments"}
      </button>
      {open && (
        <div className="thread-comments__panel">
          <p className="thread-comments__intro">Comments — what members have said about this, in the order they said it.</p>
          {comments === null ? <p>Loading…</p>
            : comments.length === 0 ? <XuEmpty className="xu-empty--compact" text="No words yet. Speak the first one." />
              : comments.map((comment) => (
                <article className="thread-comments__comment" key={comment.comment_id}>
                  <strong>{comment.author_identity}</strong>
                  <p>{comment.held ? `${comment.body} (held for the Table)` : comment.body}</p>
                  <small>{comment.created_at_unix ? new Date(comment.created_at_unix * 1000).toLocaleString() : ""}</small>
                </article>
              ))}
          {held && held.length > 0 && (
            <div className="thread-comments__held">
              <strong>Held comments — waiting for you</strong>
              <p>Moderation held these words back. Release one to publish it for every reader, or refuse it to remove it.</p>
              {held.map((comment) => (
                <article className="thread-comments__comment" key={comment.comment_id}>
                  <strong>{comment.author_identity}</strong>
                  <p>{comment.body}</p>
                  <span className="thread-comments__actions">
                    <button type="button" disabled={busy} onClick={() => place(comment, true)}>Release — publish this comment</button>
                    <button type="button" disabled={busy} onClick={() => place(comment, false)}>Refuse — remove this comment</button>
                  </span>
                </article>
              ))}
            </div>
          )}
          <form className="thread-comments__form" onSubmit={post}>
            <label htmlFor={boxId}>Add a comment</label>
            <textarea
              id={boxId}
              rows={3}
              maxLength={8192}
              value={draft}
              onChange={(event) => setDraft(event.target.value)}
              placeholder="Write your comment…"
            />
            {note && <p className="thread-comments__note" role="status">{note}</p>}
            <button type="submit" disabled={busy}>{busy ? "Posting…" : "Post comment"}</button>
          </form>
        </div>
      )}
    </div>
  );
}
