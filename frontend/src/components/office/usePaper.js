import { useCallback, useEffect, useRef, useState } from "react";
import { coreRequest } from "../../api/coreClient";

/* One open paper: load it, keep its version, save a second and a half
 * after the last change, and say plainly when someone else saved first. */
export default function usePaper(id) {
  const [paper, setPaper] = useState(null);
  const [body, setBody] = useState(null);
  const [state, setState] = useState("loading"); // loading | saved | saving | dirty | conflict | error
  const [note, setNote] = useState("");
  const pending = useRef(null);
  const timer = useRef(0);
  const version = useRef(0);
  const title = useRef(null);

  const load = useCallback(async () => {
    setState("loading");
    try {
      const r = await coreRequest(`/api/v1/office/${encodeURIComponent(id)}`);
      version.current = r.paper.version;
      setPaper(r.paper);
      setBody(r.body);
      setState("saved");
      setNote("");
    } catch (e) {
      setState("error");
      setNote(String(e.message || e));
    }
  }, [id]);

  useEffect(() => { load(); }, [load]);

  const flush = useCallback(async () => {
    window.clearTimeout(timer.current);
    if (pending.current == null && title.current == null) return;
    const sendBody = pending.current;
    const sendTitle = title.current;
    pending.current = null;
    title.current = null;
    setState("saving");
    try {
      const r = await coreRequest(`/api/v1/office/${encodeURIComponent(id)}`, {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ body: sendBody ?? body ?? "", title: sendTitle ?? undefined, version: version.current }),
      });
      version.current = r.paper.version;
      setPaper(r.paper);
      setState(pending.current != null ? "dirty" : "saved");
    } catch (e) {
      const msg = String(e.message || e);
      if (/409|saved this paper after/.test(msg)) setState("conflict");
      else setState("error");
      setNote(msg);
      if (sendBody != null && pending.current == null) pending.current = sendBody;
    }
  }, [id, body]);

  const change = useCallback((next) => {
    pending.current = next;
    setBody(next);
    setState("dirty");
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(flush, 1500);
  }, [flush]);

  const rename = useCallback((t) => {
    title.current = t;
    setPaper((p) => (p ? { ...p, title: t } : p));
    setState("dirty");
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(flush, 1500);
  }, [flush]);

  useEffect(() => () => { window.clearTimeout(timer.current); }, []);
  useEffect(() => {
    const away = () => { if (pending.current != null) flush(); };
    window.addEventListener("beforeunload", away);
    return () => window.removeEventListener("beforeunload", away);
  }, [flush]);

  const readOnly = paper ? paper.access === "read" : true;
  return { paper, body, state, note, change, rename, flush, reload: load, readOnly };
}

export const STATE_WORDS = {
  loading: "Opening...",
  saved: "Saved",
  saving: "Saving...",
  dirty: "Editing",
  conflict: "Someone else saved first",
  error: "Not saved",
};
