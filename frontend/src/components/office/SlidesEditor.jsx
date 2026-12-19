import { useEffect, useRef, useState } from "react";

/* Slides: a deck of slides with a few clean layouts, pictures, speaker
 * notes, themes, and a full-screen show driven by arrows, a clicker or a
 * controller. Export to one web page that plays anywhere. */

const LAYOUTS = [["title", "Title"], ["content", "Title and words"], ["big", "Big statement"], ["picture", "Picture"], ["split", "Words and picture"]];
const THEMES = {
  dusk: { name: "Dusk", bg: "linear-gradient(135deg,#1A1325,#2B1648)", fg: "#F2ECFA", accent: "#B391F0" },
  ivory: { name: "Ivory", bg: "#FAF7F2", fg: "#1A1325", accent: "#5E2B97" },
  royal: { name: "Royal", bg: "linear-gradient(135deg,#5E2B97,#2B1648)", fg: "#FFFFFF", accent: "#F2A541" },
  night: { name: "Night", bg: "#0B0910", fg: "#E9E3F5", accent: "#7FD1B9" },
};
const newSlide = (layout = "content") => ({ id: Math.random().toString(36).slice(2, 10), layout, title: "", body: "", image: "", notes: "" });

function parse(body) {
  try {
    const d = JSON.parse(body || "{}");
    if (Array.isArray(d.slides) && d.slides.length) return { theme: THEMES[d.theme] ? d.theme : "dusk", slides: d.slides };
  } catch { /* a fresh deck */ }
  return { theme: "dusk", slides: [{ ...newSlide("title"), title: "" }] };
}

const esc = (s) => String(s || "").replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const safeImg = (s) => (/^data:image\/(png|jpeg|gif|webp);base64,[A-Za-z0-9+/=]+$/.test(s || "") || /^https:\/\//.test(s || "") ? s : "");

function Slide({ slide, theme, big }) {
  const t = THEMES[theme];
  const img = safeImg(slide.image);
  return (
    <div className={`office-slide layout-${slide.layout}${big ? " big" : ""}`} style={{ background: t.bg, color: t.fg, "--slide-accent": t.accent }}>
      {slide.layout !== "picture" ? <h2>{slide.title || (big ? "" : "Click to add a title")}</h2> : null}
      {["content", "big", "split"].includes(slide.layout) ? (
        <div className="office-slide-words">{(slide.body || "").split("\n").filter(Boolean).map((line, i) => (slide.layout === "content" || slide.layout === "split") && /^[-*•]\s?/.test(line) ? <li key={i}>{line.replace(/^[-*•]\s?/, "")}</li> : <p key={i}>{line}</p>)}</div>
      ) : null}
      {slide.layout === "title" && slide.body ? <p className="office-slide-sub">{slide.body}</p> : null}
      {["picture", "split"].includes(slide.layout) && img ? <img src={img} alt="" /> : null}
      <i className="office-slide-mark" aria-hidden="true" />
    </div>
  );
}

function exportDeck(title, deck) {
  const t = THEMES[deck.theme];
  const slides = deck.slides.map((s) => {
    const img = safeImg(s.image);
    const words = (s.body || "").split("\n").filter(Boolean).map((l) => `<p>${esc(l)}</p>`).join("");
    return `<section>${s.layout !== "picture" ? `<h2>${esc(s.title)}</h2>` : ""}${words}${img ? `<img src="${esc(img)}" alt="">` : ""}</section>`;
  }).join("");
  const html = `<!DOCTYPE html><html><head><meta charset="utf-8"><title>${esc(title)}</title><style>html,body{margin:0;height:100%;background:#000;font-family:Inter,Arial,sans-serif}section{display:none;position:absolute;inset:0;padding:6vh 8vw;box-sizing:border-box;background:${t.bg};color:${t.fg};flex-direction:column;justify-content:center}section.on{display:flex}h2{font-size:6vh;margin:0 0 3vh;color:${t.fg}}p{font-size:3.4vh;margin:.6em 0}img{max-height:55vh;max-width:100%;object-fit:contain;margin-top:2vh}</style></head><body>${slides}<script>let i=0;const s=[...document.querySelectorAll('section')];const show=()=>s.forEach((x,j)=>x.classList.toggle('on',j===i));show();addEventListener('keydown',e=>{if(['ArrowRight',' ','PageDown'].includes(e.key))i=Math.min(s.length-1,i+1);if(['ArrowLeft','PageUp'].includes(e.key))i=Math.max(0,i-1);show()});addEventListener('click',()=>{i=Math.min(s.length-1,i+1);show()});<\/script></body></html>`;
  const url = URL.createObjectURL(new Blob([html], { type: "text/html" }));
  const a = document.createElement("a");
  a.href = url; a.download = `${title}.html`; a.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export default function SlidesEditor({ paper, body, readOnly, onChange }) {
  const [deck, setDeck] = useState(() => parse(body));
  const [at, setAt] = useState(0);
  const [showing, setShowing] = useState(false);
  const stage = useRef(null);
  const slide = deck.slides[Math.min(at, deck.slides.length - 1)];

  useEffect(() => { setDeck(parse(body)); }, [paper && paper.id]); // eslint-disable-line react-hooks/exhaustive-deps

  function commit(next) { setDeck(next); onChange(JSON.stringify(next)); }
  function edit(patch) { commit({ ...deck, slides: deck.slides.map((s, i) => (i === at ? { ...s, ...patch } : s)) }); }
  function add(layout) { const slides = [...deck.slides]; slides.splice(at + 1, 0, newSlide(layout)); commit({ ...deck, slides }); setAt(at + 1); }
  function dup() { const slides = [...deck.slides]; slides.splice(at + 1, 0, { ...slide, id: newSlide().id }); commit({ ...deck, slides }); setAt(at + 1); }
  function remove() { if (deck.slides.length < 2) return; const slides = deck.slides.filter((_, i) => i !== at); commit({ ...deck, slides }); setAt(Math.max(0, at - 1)); }
  function shift(d) { const j = at + d; if (j < 0 || j >= deck.slides.length) return; const slides = [...deck.slides]; [slides[at], slides[j]] = [slides[j], slides[at]]; commit({ ...deck, slides }); setAt(j); }
  function picture(file) {
    if (!file) return;
    if (file.size > 1.5 * 1024 * 1024) { window.alert("Pictures on a slide can be up to 1.5 MB."); return; }
    const r = new FileReader();
    r.onload = () => edit({ image: r.result, layout: slide.layout === "picture" || slide.layout === "split" ? slide.layout : "split" });
    r.readAsDataURL(file);
  }

  async function present() {
    setShowing(true);
    try { await stage.current?.requestFullscreen?.(); } catch { /* windowed show is fine */ }
  }
  useEffect(() => {
    if (!showing) return undefined;
    const key = (e) => {
      if (["ArrowRight", " ", "PageDown", "Enter"].includes(e.key)) { e.preventDefault(); setAt((i) => Math.min(deck.slides.length - 1, i + 1)); }
      if (["ArrowLeft", "PageUp", "Backspace"].includes(e.key)) { e.preventDefault(); setAt((i) => Math.max(0, i - 1)); }
      if (e.key === "Escape") { setShowing(false); if (document.fullscreenElement) document.exitFullscreen().catch(() => {}); }
    };
    const out = () => { if (!document.fullscreenElement) setShowing(false); };
    window.addEventListener("keydown", key);
    document.addEventListener("fullscreenchange", out);
    return () => { window.removeEventListener("keydown", key); document.removeEventListener("fullscreenchange", out); };
  }, [showing, deck.slides.length]);

  return (
    <div className="office-slides">
      <div className="office-toolbar" role="toolbar" aria-label="Slide tools">
        {!readOnly ? <>
          <select aria-label="Add a slide" value="" onChange={(e) => e.target.value && add(e.target.value)}>
            <option value="">+ New slide</option>
            {LAYOUTS.map(([v, w]) => <option key={v} value={v}>{w}</option>)}
          </select>
          <select aria-label="Layout" value={slide.layout} onChange={(e) => edit({ layout: e.target.value })}>{LAYOUTS.map(([v, w]) => <option key={v} value={v}>{w}</option>)}</select>
          <select aria-label="Theme" value={deck.theme} onChange={(e) => commit({ ...deck, theme: e.target.value })}>{Object.entries(THEMES).map(([k, t]) => <option key={k} value={k}>{t.name}</option>)}</select>
          <label className="office-file">Picture<input type="file" accept="image/png,image/jpeg,image/gif,image/webp" onChange={(e) => picture(e.target.files[0])} /></label>
          <button type="button" onClick={dup}>Duplicate</button>
          <button type="button" onClick={() => shift(-1)} title="Move earlier">↑</button>
          <button type="button" onClick={() => shift(1)} title="Move later">↓</button>
          <button type="button" onClick={remove} disabled={deck.slides.length < 2}>Remove</button>
        </> : <span className="office-readonly">Read only</span>}
        <button type="button" onClick={() => exportDeck(paper ? paper.title : "Slides", deck)}>Save as web page</button>
        <button type="button" className="primary" onClick={present}>▶ Present</button>
      </div>
      <div className="office-slides-body">
        <ol className="office-thumbs">
          {deck.slides.map((s, i) => (
            <li key={s.id}><button type="button" className={i === at ? "on" : ""} onClick={() => setAt(i)} aria-label={`Slide ${i + 1}`}><span>{i + 1}</span><Slide slide={s} theme={deck.theme} /></button></li>
          ))}
        </ol>
        <section className="office-stage-edit">
          <Slide slide={slide} theme={deck.theme} />
          {!readOnly ? (
            <div className="office-slide-fields">
              {slide.layout !== "picture" ? <input value={slide.title} maxLength={160} placeholder="Title" onChange={(e) => edit({ title: e.target.value })} /> : null}
              {slide.layout !== "picture" ? <textarea rows={4} value={slide.body} maxLength={3000} placeholder={slide.layout === "title" ? "Subtitle" : "Words. Start a line with - for a bullet."} onChange={(e) => edit({ body: e.target.value })} /> : null}
              <textarea rows={2} value={slide.notes} maxLength={3000} placeholder="Speaker notes (only you see these)" onChange={(e) => edit({ notes: e.target.value })} />
            </div>
          ) : slide.notes ? <p className="office-notes">{slide.notes}</p> : null}
        </section>
      </div>
      <div ref={stage} className={`office-show${showing ? " on" : ""}`} onClick={() => setAt((i) => Math.min(deck.slides.length - 1, i + 1))}>
        {showing ? <><Slide slide={slide} theme={deck.theme} big /><span className="office-show-count">{at + 1} / {deck.slides.length}</span></> : null}
      </div>
    </div>
  );
}
