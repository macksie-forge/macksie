/* What a shared doc may carry. Papers travel between members, so a doc's
 * HTML is cleaned on the way in and on the way out: an allowlist of tags,
 * links only to the web or mail, pictures only inline or from the web, a
 * few styles, and never a script, a frame, a form or an on* handler. */

const TAGS = new Set(["P", "BR", "B", "STRONG", "I", "EM", "U", "S", "STRIKE", "SUB", "SUP", "SPAN", "DIV", "H1", "H2", "H3", "H4", "BLOCKQUOTE", "PRE", "CODE", "UL", "OL", "LI", "A", "IMG", "HR", "TABLE", "THEAD", "TBODY", "TR", "TH", "TD", "FONT", "MARK", "INPUT", "LABEL"]);
const STYLES = new Set(["text-align", "color", "background-color", "font-weight", "font-style", "text-decoration", "font-size", "width"]);

function safeUrl(url, forImage) {
  const u = String(url || "").trim();
  if (forImage && /^data:image\/(png|jpeg|gif|webp);base64,[A-Za-z0-9+/=]+$/.test(u)) return u;
  if (/^https:\/\//i.test(u)) return u;
  if (!forImage && /^(http:\/\/|mailto:)/i.test(u)) return u;
  return "";
}

function cleanStyle(style) {
  return String(style || "")
    .split(";")
    .map((d) => d.split(":").map((x) => x.trim()))
    .filter(([k, v]) => k && v && STYLES.has(k.toLowerCase()) && !/url\(|expression|javascript/i.test(v))
    .map(([k, v]) => `${k.toLowerCase()}: ${v}`)
    .join("; ");
}

function walk(node, doc) {
  for (const child of [...node.childNodes]) {
    if (child.nodeType === 3) continue;
    if (child.nodeType !== 1) { child.remove(); continue; }
    const tag = child.tagName;
    if (!TAGS.has(tag)) {
      if (["SCRIPT", "STYLE", "IFRAME", "OBJECT", "EMBED", "FORM", "SVG", "MATH", "LINK", "META", "TEMPLATE"].includes(tag)) { child.remove(); continue; }
      const frag = doc.createDocumentFragment();
      while (child.firstChild) frag.appendChild(child.firstChild);
      child.replaceWith(frag);
      walk(node, doc);
      return;
    }
    for (const attr of [...child.attributes]) {
      const name = attr.name.toLowerCase();
      let keep = false;
      if (name === "style") { const s = cleanStyle(attr.value); if (s) { child.setAttribute("style", s); keep = true; } }
      else if (name === "href" && tag === "A") { const u = safeUrl(attr.value, false); if (u) { child.setAttribute("href", u); keep = true; } }
      else if (name === "src" && tag === "IMG") { const u = safeUrl(attr.value, true); if (u) { child.setAttribute("src", u); keep = true; } }
      else if (["alt", "colspan", "rowspan", "color"].includes(name)) keep = true;
      else if (tag === "INPUT" && (name === "type" || name === "checked")) keep = name !== "type" || attr.value === "checkbox";
      else if (name === "class" && /^(check|done)$/.test(attr.value)) keep = true;
      if (!keep) child.removeAttribute(attr.name);
    }
    if (tag === "INPUT" && child.getAttribute("type") !== "checkbox") { child.remove(); continue; }
    if (tag === "A") { child.setAttribute("target", "_blank"); child.setAttribute("rel", "noopener noreferrer"); }
    if (tag === "IMG" && !child.getAttribute("src")) { child.remove(); continue; }
    walk(child, doc);
  }
}

export function cleanHtml(html) {
  if (typeof DOMParser === "undefined") return "";
  const doc = new DOMParser().parseFromString(`<body>${html || ""}</body>`, "text/html");
  walk(doc.body, doc);
  return doc.body.innerHTML;
}
