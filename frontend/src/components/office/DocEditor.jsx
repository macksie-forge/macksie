import { useEffect, useRef, useState } from "react";
import { cleanHtml } from "../../api/officeSafe";

/* Docs: a writing page with the tools people reach for. The page is the
 * browser's own editable surface; everything that comes in or goes out is
 * cleaned (officeSafe.js), so a shared doc can never carry a script. */

const BLOCKS = [["p", "Normal"], ["h1", "Title"], ["h2", "Heading"], ["h3", "Subheading"], ["blockquote", "Quote"], ["pre", "Code"]];
const COLOURS = ["#F2ECFA", "#B391F0", "#5E2B97", "#E8556D", "#F2A541", "#5DBB7A", "#4FA3E0", "#1A1325"];

function download(name, type, data) {
  const url = URL.createObjectURL(new Blob([data], { type }));
  const a = document.createElement("a");
  a.href = url; a.download = name; a.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

const docShell = (title, html) => `<!DOCTYPE html><html><head><meta charset="utf-8"><title>${title.replace(/</g, "&lt;")}</title><style>body{font-family:Inter,Arial,sans-serif;max-width:46rem;margin:2rem auto;line-height:1.6}img{max-width:100%}table{border-collapse:collapse}td,th{border:1px solid #999;padding:4px 8px}</style></head><body>${html}</body></html>`;

export default function DocEditor({ paper, body, readOnly, onChange }) {
  const page = useRef(null);
  const [words, setWords] = useState(0);
  const [find, setFind] = useState("");
  const loaded = useRef(false);

  useEffect(() => {
    if (!page.current || loaded.current) return;
    page.current.innerHTML = cleanHtml(body || "<p></p>");
    loaded.current = true;
    count();
  }, [body]);

  function count() {
    const t = page.current ? page.current.innerText : "";
    setWords((t.match(/\S+/g) || []).length);
  }

  function changed() {
    count();
    onChange(cleanHtml(page.current.innerHTML));
  }

  function run(cmd, value) {
    if (readOnly) return;
    page.current.focus();
    document.execCommand(cmd, false, value);
    changed();
  }

  function link() {
    const url = window.prompt("Link to (https://...)");
    if (url) run("createLink", url);
  }

  function picture(file) {
    if (!file) return;
    if (file.size > 1.5 * 1024 * 1024) { window.alert("Pictures in a doc can be up to 1.5 MB."); return; }
    const reader = new FileReader();
    reader.onload = () => run("insertImage", reader.result);
    reader.readAsDataURL(file);
  }

  function table() {
    const rows = Number(window.prompt("How many rows?", "3")) || 0;
    const cols = Number(window.prompt("How many columns?", "3")) || 0;
    if (rows < 1 || cols < 1 || rows > 50 || cols > 12) return;
    const row = `<tr>${"<td>&nbsp;</td>".repeat(cols)}</tr>`;
    run("insertHTML", `<table><tbody>${row.repeat(rows)}</tbody></table><p></p>`);
  }

  function checklist() {
    run("insertHTML", `<div class="check"><input type="checkbox"> <span>&nbsp;</span></div>`);
  }

  function onPaste(e) {
    if (readOnly) return;
    const html = e.clipboardData.getData("text/html");
    if (html) {
      e.preventDefault();
      document.execCommand("insertHTML", false, cleanHtml(html));
      changed();
    }
  }

  function onClick(e) {
    if (e.target && e.target.type === "checkbox") {
      if (readOnly) { e.preventDefault(); return; }
      if (e.target.checked) e.target.setAttribute("checked", ""); else e.target.removeAttribute("checked");
      changed();
    }
  }

  function onKey(e) {
    if ((e.ctrlKey || e.metaKey) && e.key === "s") { e.preventDefault(); changed(); }
    if ((e.ctrlKey || e.metaKey) && e.key === "k") { e.preventDefault(); link(); }
  }

  function findNext() {
    if (find && window.find) window.find(find, false, false, true);
  }

  async function importFile(file) {
    if (!file || readOnly) return;
    const text = await file.text();
    const html = /\.html?$/i.test(file.name) ? cleanHtml(new DOMParser().parseFromString(text, "text/html").body.innerHTML)
      : text.split(/\n{2,}/).map((p) => `<p>${p.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/\n/g, "<br>")}</p>`).join("");
    page.current.innerHTML = html;
    changed();
  }

  const t = paper ? paper.title : "Untitled";
  const html = () => cleanHtml(page.current ? page.current.innerHTML : "");

  return (
    <div className="office-doc">
      {!readOnly ? (
        <div className="office-toolbar" role="toolbar" aria-label="Writing tools">
          <button type="button" title="Undo (Ctrl+Z)" onClick={() => run("undo")}>↶</button>
          <button type="button" title="Redo (Ctrl+Y)" onClick={() => run("redo")}>↷</button>
          <select aria-label="Paragraph style" onChange={(e) => { run("formatBlock", e.target.value); e.target.selectedIndex = 0; }} defaultValue="">
            <option value="" disabled>Style</option>
            {BLOCKS.map(([v, w]) => <option key={v} value={v}>{w}</option>)}
          </select>
          <button type="button" title="Bold (Ctrl+B)" onClick={() => run("bold")}><b>B</b></button>
          <button type="button" title="Italic (Ctrl+I)" onClick={() => run("italic")}><i>I</i></button>
          <button type="button" title="Underline (Ctrl+U)" onClick={() => run("underline")}><u>U</u></button>
          <button type="button" title="Strike through" onClick={() => run("strikeThrough")}><s>S</s></button>
          <span className="office-swatches" aria-label="Text colour">
            {COLOURS.map((c) => <button key={c} type="button" title={`Colour ${c}`} style={{ background: c }} onClick={() => run("foreColor", c)} />)}
          </span>
          <button type="button" title="Highlight" onClick={() => run("hiliteColor", "#5E2B97")}>▮</button>
          <button type="button" title="Bulleted list" onClick={() => run("insertUnorderedList")}>• List</button>
          <button type="button" title="Numbered list" onClick={() => run("insertOrderedList")}>1. List</button>
          <button type="button" title="Checklist" onClick={checklist}>☑</button>
          <button type="button" title="Align left" onClick={() => run("justifyLeft")}>⯇</button>
          <button type="button" title="Centre" onClick={() => run("justifyCenter")}>≡</button>
          <button type="button" title="Align right" onClick={() => run("justifyRight")}>⯈</button>
          <button type="button" title="Link (Ctrl+K)" onClick={link}>Link</button>
          <label className="office-file" title="Picture">Picture<input type="file" accept="image/png,image/jpeg,image/gif,image/webp" onChange={(e) => picture(e.target.files[0])} /></label>
          <button type="button" title="Table" onClick={table}>Table</button>
          <button type="button" title="Line" onClick={() => run("insertHorizontalRule")}>―</button>
          <button type="button" title="Clear formatting" onClick={() => run("removeFormat")}>Clear</button>
        </div>
      ) : <p className="office-readonly">You can read this doc. Ask {paper && paper.owner} to let you edit.</p>}
      <article
        ref={page}
        className="office-paper"
        contentEditable={!readOnly}
        suppressContentEditableWarning
        spellCheck
        onInput={changed}
        onPaste={onPaste}
        onClick={onClick}
        onKeyDown={onKey}
        aria-label="Doc"
      />
      <footer className="office-docfoot">
        <span>{words} {words === 1 ? "word" : "words"}</span>
        <span className="office-find"><input value={find} placeholder="Find" onChange={(e) => setFind(e.target.value)} onKeyDown={(e) => e.key === "Enter" && findNext()} /><button type="button" onClick={findNext}>Find</button></span>
        <span className="office-exports">
          {!readOnly ? <label className="office-file">Open file<input type="file" accept=".txt,.md,.html,.htm" onChange={(e) => importFile(e.target.files[0])} /></label> : null}
          <button type="button" onClick={() => download(`${t}.doc`, "application/msword", docShell(t, html()))}>Word</button>
          <button type="button" onClick={() => download(`${t}.html`, "text/html", docShell(t, html()))}>Web page</button>
          <button type="button" onClick={() => download(`${t}.txt`, "text/plain", page.current ? page.current.innerText : "")}>Text</button>
          <button type="button" onClick={() => window.print()}>Print or PDF</button>
        </span>
      </footer>
    </div>
  );
}
