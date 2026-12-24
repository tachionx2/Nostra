// Da un testo Markdown a un documento Word (.docx), senza librerie esterne.
const x = t => String(t).replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f]/g, "").replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const CRC = (() => { const t = new Uint32Array(256); for (let n = 0; n < 256; n++) { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; t[n] = c >>> 0 } return t })();
const crc = b => { let c = ~0; for (const v of b) c = CRC[(c ^ v) & 255] ^ (c >>> 8); return ~c >>> 0 };
/** Archivio zip senza compressione: basta per un documento di testo. */
export function zip(file) {
  const enc = new TextEncoder, parti = [], indice = []; let pos = 0;
  const n16 = v => [v & 255, v >>> 8 & 255], n32 = v => [v & 255, v >>> 8 & 255, v >>> 16 & 255, v >>> 24 & 255];
  for (const [nome, testo] of file) {
    const n = enc.encode(nome), d = typeof testo === "string" ? enc.encode(testo) : testo, c = crc(d), comune = [...n16(20), ...n16(0x800), ...n16(0), ...n16(0), ...n16(0x21), ...n32(c), ...n32(d.length), ...n32(d.length), ...n16(n.length), ...n16(0)];
    const t = new Uint8Array([0x50, 0x4b, 3, 4, ...comune, ...n]); parti.push(t, d);
    indice.push(new Uint8Array([0x50, 0x4b, 1, 2, ...n16(20), ...comune, ...n16(0), ...n16(0), ...n16(0), ...n32(0), ...n32(pos), ...n])); pos += t.length + d.length;
  }
  const li = indice.reduce((a, b) => a + b.length, 0);
  return new Blob([...parti, ...indice, new Uint8Array([0x50, 0x4b, 5, 6, 0, 0, 0, 0, ...n16(file.length), ...n16(file.length), ...n32(li), ...n32(pos), 0, 0])]);
}
// Grassetto, corsivo, codice e link dentro una riga.
function righe(t, base = "") {
  const o = []; let m; const re = /(\*\*\*)(.+?)\1|(\*\*)(.+?)\3|(\*)(?=\S)(.+?)\5|`([^`]+)`|\[([^\]]+)\]\((https?:[^)\s]+)\)/g; let i = 0;
  const r = (s, p = "") => s && o.push(`<w:r>${base || p ? `<w:rPr>${base}${p}</w:rPr>` : ""}<w:t xml:space="preserve">${x(s)}</w:t></w:r>`);
  while ((m = re.exec(t))) { r(t.slice(i, m.index)); if (m[2]) r(m[2], "<w:b/><w:i/>"); else if (m[4]) r(m[4], "<w:b/>"); else if (m[6]) r(m[6], "<w:i/>"); else if (m[7]) r(m[7], '<w:rFonts w:ascii="Consolas" w:hAnsi="Consolas"/>'); else { r(m[8]); r(" (" + m[9] + ")", '<w:color w:val="1F5FA8"/>') } i = re.lastIndex }
  r(t.slice(i)); return o.join("");
}
const par = (dentro, stile = "", extra = "") => `<w:p>${stile || extra ? `<w:pPr>${stile ? `<w:pStyle w:val="${stile}"/>` : ""}${extra}</w:pPr>` : ""}${dentro}</w:p>`;
export function docx(markdown, titolo = "Documento") {
  const c = [], L = String(markdown).replace(/\r/g, "").split("\n"); let i = 0;
  while (i < L.length) {
    const l = L[i]; let m;
    if (/^\s*(```|~~~)/.test(l)) { const f = l.trim().slice(0, 3); i++; while (i < L.length && !L[i].trim().startsWith(f)) c.push(par(`<w:r><w:rPr><w:rFonts w:ascii="Consolas" w:hAnsi="Consolas"/><w:sz w:val="19"/></w:rPr><w:t xml:space="preserve">${x(L[i++])}</w:t></w:r>`, "", '<w:shd w:val="clear" w:fill="F1F3F2"/><w:spacing w:after="0"/>')); i++; continue }
    if ((m = l.match(/^(#{1,6})\s+(.*)$/))) { c.push(par(righe(m[2].replace(/\s+#+\s*$/, "")), "Titolo" + Math.min(4, m[1].length))); i++; continue }
    if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(l)) { c.push(par("", "", '<w:pBdr><w:bottom w:val="single" w:sz="6" w:space="1" w:color="999999"/></w:pBdr>')); i++; continue }
    if (/^\s*\|.*\|\s*$/.test(l) && /^\s*\|?[\s:|-]+\|[\s:|-]*$/.test(L[i + 1] || "")) {
      const riga = s => s.trim().replace(/^\||\|$/g, "").split("|").map(v => v.trim()), t = [riga(l)]; i += 2; while (i < L.length && /^\s*\|.*\|\s*$/.test(L[i])) t.push(riga(L[i++]));
      const col = Math.max(...t.map(r => r.length));
      c.push(`<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="pct"/><w:tblBorders>${["top", "left", "bottom", "right", "insideH", "insideV"].map(b => `<w:${b} w:val="single" w:sz="4" w:color="999999"/>`).join("")}</w:tblBorders></w:tblPr>${t.map((r, k) => `<w:tr>${Array.from({ length: col }, (_, j) => `<w:tc><w:tcPr><w:tcW w:w="0" w:type="auto"/></w:tcPr>${par(righe(r[j] || "", k ? "" : "<w:b/>"))}</w:tc>`).join("")}</w:tr>`).join("")}</w:tbl>`, par("")); continue;
    }
    if ((m = l.match(/^(\s*)([-*+]|\d+[.)])\s+(.*)$/))) { const liv = Math.min(3, Math.floor(m[1].replace(/\t/g, "    ").length / 2)); c.push(par(righe(m[3].replace(/^\[( |x)\]\s*/i, (_, v) => v === " " ? "☐ " : "☑ ")), "", `<w:numPr><w:ilvl w:val="${liv}"/><w:numId w:val="${/\d/.test(m[2]) ? 2 : 1}"/></w:numPr>`)); i++; continue }
    if ((m = l.match(/^\s*>\s?(.*)$/))) { c.push(par(righe(m[1], "<w:i/>"), "", '<w:ind w:left="567"/>')); i++; continue }
    if (!l.trim()) { i++; continue }
    const p = [l.trim()]; i++; while (i < L.length && L[i].trim() && !/^\s*(#{1,6}\s|```|~~~|>|\||[-*+]\s|\d+[.)]\s)/.test(L[i])) p.push(L[i++].trim());
    c.push(par(righe(p.join(" "))));
  }
  const ns = 'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"', tit = (n, sz) => `<w:style w:type="paragraph" w:styleId="Titolo${n}"><w:name w:val="heading ${n}"/><w:basedOn w:val="Normale"/><w:next w:val="Normale"/><w:pPr><w:keepNext/><w:spacing w:before="${n === 1 ? 360 : 240}" w:after="120"/><w:outlineLvl w:val="${n - 1}"/></w:pPr><w:rPr><w:b/><w:sz w:val="${sz}"/></w:rPr></w:style>`;
  const liv = (f, t) => Array.from({ length: 4 }, (_, k) => `<w:lvl w:ilvl="${k}"><w:start w:val="1"/><w:numFmt w:val="${f}"/><w:lvlText w:val="${f === "bullet" ? "•" : `%${k + 1}.`}"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="${567 * (k + 1)}" w:hanging="340"/></w:pPr></w:lvl>`).join("");
  return new Blob([zip([
    ["[Content_Types].xml", `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>`],
    ["_rels/.rels", `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>`],
    ["docProps/core.xml", `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>${x(titolo)}</dc:title></cp:coreProperties>`],
    ["word/_rels/document.xml.rels", `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering" Target="numbering.xml"/></Relationships>`],
    ["word/styles.xml", `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles ${ns}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:cs="Calibri"/><w:sz w:val="22"/><w:lang w:val="it-IT"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="140" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normale"><w:name w:val="Normal"/></w:style>${tit(1, 36)}${tit(2, 30)}${tit(3, 26)}${tit(4, 24)}</w:styles>`],
    ["word/numbering.xml", `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:numbering ${ns}><w:abstractNum w:abstractNumId="0"><w:multiLevelType w:val="hybridMultilevel"/>${liv("bullet")}</w:abstractNum><w:abstractNum w:abstractNumId="1"><w:multiLevelType w:val="hybridMultilevel"/>${liv("decimal")}</w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num></w:numbering>`],
    ["word/document.xml", `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document ${ns}><w:body>${c.join("") || par("")}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1417" w:right="1134" w:bottom="1134" w:left="1134" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>`],
  ])], { type: "application/vnd.openxmlformats-officedocument.wordprocessingml.document" });
}

// ---------- altri formati: LibreOffice, PowerPoint, Excel ----------
const DICH = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>';
/** Toglie i segni del Markdown da una riga. */
export const piano = t => String(t).replace(/!\[[^\]]*\]\([^)]*\)/g, "").replace(/\[([^\]]+)\]\((https?:[^)\s]+)\)/g, "$1 ($2)").replace(/(\*\*\*|\*\*|\*|`)(.+?)\1/g, "$2").replace(/\$\$?([^$]+)\$\$?/g, "$1").trim();
/** Il testo diviso in blocchi: titoli, paragrafi, voci di elenco, tabelle, codice. */
export function blocchi(markdown) {
  const o = [], L = String(markdown).replace(/\r/g, "").split("\n"); let i = 0, m;
  while (i < L.length) {
    const l = L[i];
    if (/^\s*(```|~~~)/.test(l)) { const f = l.trim().slice(0, 3), c = []; i++; while (i < L.length && !L[i].trim().startsWith(f)) c.push(L[i++]); i++; o.push({ t: "codice", x: c.join("\n") }); continue }
    if ((m = l.match(/^(#{1,6})\s+(.*)$/))) { o.push({ t: "titolo", l: m[1].length, x: m[2].replace(/\s+#+\s*$/, "") }); i++; continue }
    if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(l)) { o.push({ t: "riga" }); i++; continue }
    if (/^\s*\|.*\|\s*$/.test(l) && /^\s*\|?[\s:|-]+\|[\s:|-]*$/.test(L[i + 1] || "")) { const riga = s => s.trim().replace(/^\||\|$/g, "").split("|").map(v => v.trim()), r = [riga(l)]; i += 2; while (i < L.length && /^\s*\|.*\|\s*$/.test(L[i])) r.push(riga(L[i++])); o.push({ t: "tabella", r }); continue }
    if ((m = l.match(/^(\s*)([-*+]|\d+[.)])\s+(.*)$/))) { o.push({ t: "voce", liv: Math.min(3, Math.floor(m[1].replace(/\t/g, "    ").length / 2)), num: /\d/.test(m[2]), x: m[3] }); i++; continue }
    if ((m = l.match(/^\s*>\s?(.*)$/))) { o.push({ t: "citazione", x: m[1] }); i++; continue }
    if (!l.trim()) { i++; continue }
    const p = [l.trim()]; i++; while (i < L.length && L[i].trim() && !/^\s*(#{1,6}\s|```|~~~|>|\||[-*+]\s|\d+[.)]\s)/.test(L[i])) p.push(L[i++].trim());
    o.push({ t: "par", x: p.join(" ") });
  }
  return o;
}

/** Documento di testo OpenDocument (.odt) per LibreOffice. */
export function odt(markdown, titolo = "Documento") {
  const span = t => { const o = []; let m, i = 0; const re = /(\*\*\*)(.+?)\1|(\*\*)(.+?)\3|(\*)(?=\S)(.+?)\5|`([^`]+)`|\[([^\]]+)\]\((https?:[^)\s]+)\)/g; const s = (v, st) => v && o.push(st ? `<text:span text:style-name="${st}">${x(v)}</text:span>` : x(v));
    while ((m = re.exec(t))) { s(t.slice(i, m.index)); if (m[2]) s(m[2], "GC"); else if (m[4]) s(m[4], "G"); else if (m[6]) s(m[6], "C"); else if (m[7]) s(m[7], "M"); else o.push(`<text:a xlink:type="simple" xlink:href="${x(m[9])}">${x(m[8])}</text:a>`); i = re.lastIndex } s(t.slice(i)); return o.join("") };
  const B = blocchi(markdown), c = []; let n = 0;
  for (let i = 0; i < B.length; i++) {
    const b = B[i];
    if (b.t === "titolo") c.push(`<text:h text:style-name="T${Math.min(4, b.l)}" text:outline-level="${Math.min(4, b.l)}">${span(b.x)}</text:h>`);
    else if (b.t === "par") c.push(`<text:p text:style-name="P">${span(b.x)}</text:p>`);
    else if (b.t === "citazione") c.push(`<text:p text:style-name="Q">${span(b.x)}</text:p>`);
    else if (b.t === "riga") c.push('<text:p text:style-name="R"/>');
    else if (b.t === "codice") for (const r of b.x.split("\n")) c.push(`<text:p text:style-name="K">${x(r).replace(/ {2,}/g, s => `<text:s text:c="${s.length}"/>`)}</text:p>`);
    else if (b.t === "voce") { const v = []; while (i < B.length && B[i].t === "voce" && (B[i].num === b.num || B[i].liv > 0)) v.push(B[i++]); i--; c.push(`<text:list text:style-name="${v[0].num ? "LN" : "LP"}">${v.map(e => `${"<text:list-item><text:list>".repeat(e.liv)}<text:list-item><text:p text:style-name="P">${span(e.x.replace(/^\[( |x)\]\s*/i, (_, k) => k === " " ? "☐ " : "☑ "))}</text:p></text:list-item>${"</text:list></text:list-item>".repeat(e.liv)}`).join("")}</text:list>`) }
    else if (b.t === "tabella") { const col = Math.max(...b.r.map(r => r.length)); c.push(`<table:table table:name="Tabella${++n}" table:style-name="TB"><table:table-column table:number-columns-repeated="${col}"/>${b.r.map((r, k) => `<table:table-row>${Array.from({ length: col }, (_, j) => `<table:table-cell table:style-name="CE" office:value-type="string"><text:p text:style-name="${k ? "P0" : "PG"}">${span(r[j] || "")}</text:p></table:table-cell>`).join("")}</table:table-row>`).join("")}</table:table>`, '<text:p text:style-name="P"/>') }
  }
  const NS = 'xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:meta="urn:oasis:names:tc:opendocument:xmlns:meta:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" office:version="1.3"';
  const par = (n, p, t = "") => `<style:style style:name="${n}" style:family="paragraph"><style:paragraph-properties ${p}/>${t ? `<style:text-properties ${t}/>` : ""}</style:style>`, car = (n, t) => `<style:style style:name="${n}" style:family="text"><style:text-properties ${t}/></style:style>`, G = 'fo:font-weight="bold" style:font-weight-asian="bold" style:font-weight-complex="bold"', C = 'fo:font-style="italic" style:font-style-asian="italic" style:font-style-complex="italic"', MONO = 'style:font-name="Liberation Mono" fo:font-family="\'Liberation Mono\', Consolas, monospace" fo:font-size="9.5pt"';
  const liste = (n, f) => `<text:list-style style:name="${n}">${[1, 2, 3, 4].map(k => `<text:list-level-style-${f ? "number" : "bullet"} text:level="${k}" ${f ? 'style:num-format="1" style:num-suffix="."' : 'text:bullet-char="•"'}><style:list-level-properties text:list-level-position-and-space-mode="label-alignment"><style:list-level-label-alignment text:label-followed-by="listtab" fo:text-indent="-0.6cm" fo:margin-left="${k}cm"/></style:list-level-properties></text:list-level-style-${f ? "number" : "bullet"}>`).join("")}</text:list-style>`;
  return new Blob([zip([
    ["mimetype", "application/vnd.oasis.opendocument.text"],
    ["META-INF/manifest.xml", `<?xml version="1.0" encoding="UTF-8"?><manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.3"><manifest:file-entry manifest:full-path="/" manifest:media-type="application/vnd.oasis.opendocument.text"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/><manifest:file-entry manifest:full-path="styles.xml" manifest:media-type="text/xml"/><manifest:file-entry manifest:full-path="meta.xml" manifest:media-type="text/xml"/></manifest:manifest>`],
    ["meta.xml", `<?xml version="1.0" encoding="UTF-8"?><office:document-meta ${NS}><office:meta><dc:title>${x(titolo)}</dc:title><meta:generator>Nostra</meta:generator></office:meta></office:document-meta>`],
    ["styles.xml", `<?xml version="1.0" encoding="UTF-8"?><office:document-styles ${NS}><office:styles><style:default-style style:family="paragraph"><style:paragraph-properties fo:margin-bottom="0.25cm" fo:line-height="130%"/><style:text-properties style:font-name="Liberation Sans" fo:font-family="'Liberation Sans', Arial, sans-serif" fo:font-size="11pt" fo:language="it" fo:country="IT"/></style:default-style></office:styles><office:automatic-styles><style:page-layout style:name="PL"><style:page-layout-properties fo:page-width="21cm" fo:page-height="29.7cm" fo:margin-top="2.5cm" fo:margin-bottom="2cm" fo:margin-left="2cm" fo:margin-right="2cm"/></style:page-layout></office:automatic-styles><office:master-styles><style:master-page style:name="Standard" style:page-layout-name="PL"/></office:master-styles></office:document-styles>`],
    ["content.xml", `<?xml version="1.0" encoding="UTF-8"?><office:document-content ${NS}><office:automatic-styles>${[[1, 18], [2, 15], [3, 13], [4, 12]].map(([k, s]) => par("T" + k, `fo:margin-top="${k === 1 ? .6 : .4}cm" fo:margin-bottom="0.2cm" fo:keep-with-next="always"`, `${G} fo:font-size="${s}pt" style:font-size-asian="${s}pt"`)).join("")}${par("P", 'fo:margin-bottom="0.25cm"')}${par("P0", 'fo:margin-bottom="0cm"')}${par("PG", 'fo:margin-bottom="0cm"', G)}${par("Q", 'fo:margin-left="1cm" fo:margin-bottom="0.25cm"', C)}${par("K", 'fo:margin-bottom="0cm" fo:background-color="#f1f3f2"', MONO)}${par("R", 'fo:border-bottom="0.5pt solid #999999" fo:margin-bottom="0.3cm"')}${car("G", G)}${car("C", C)}${car("GC", G + " " + C)}${car("M", MONO)}<style:style style:name="TB" style:family="table"><style:table-properties style:width="17cm" table:align="margins"/></style:style><style:style style:name="CE" style:family="table-cell"><style:table-cell-properties fo:padding="0.1cm" fo:border="0.5pt solid #999999"/></style:style>${liste("LP", false)}${liste("LN", true)}</office:automatic-styles><office:body><office:text>${c.join("") || '<text:p text:style-name="P"/>'}</office:text></office:body></office:document-content>`],
  ])], { type: "application/vnd.oasis.opendocument.text" });
}

/** Foglio di calcolo (.xlsx): un foglio per ogni tabella del testo. */
export function xlsx(markdown) {
  let T = blocchi(markdown).filter(b => b.t === "tabella").map(b => b.r);
  if (!T.length) T = [String(markdown).split("\n").filter(l => l.trim()).map(l => /[;\t]/.test(l) ? l.split(/[;\t]/).map(v => v.trim()) : [piano(l.replace(/^\s*(#{1,6}|[-*+]|\d+[.)])\s+/, ""))])];
  const col = n => { let s = ""; for (n++; n > 0; n = Math.floor((n - 1) / 26)) s = String.fromCharCode(65 + (n - 1) % 26) + s; return s };
  const cella = (v, r, c, testa) => {
    const rif = `r="${col(c)}${r + 1}"`, t = piano(v); if (!t) return "";
    if (!testa && /^=[A-Za-z0-9(+\-]/.test(t)) return `<c ${rif}><f>${x(t.slice(1))}</f></c>`;
    // Numeri scritti all'italiana (1.234,56) o all'inglese (1,234.56), anche con % o €.
    const m = !testa && t.match(/^([€$£]\s*)?([+-]?(?:\d{1,3}(?:[.\u00a0 ]\d{3})+|\d+)(?:,\d+)?|[+-]?(?:\d{1,3}(?:,\d{3})+|\d+)(?:\.\d+)?)(\s*[€$£])?(\s*%)?$/);
    if (m && !/^0\d/.test(m[2])) { const it = /,\d+$/.test(m[2]) || /^[+-]?\d{1,3}(\.\d{3})+$/.test(m[2]), n = +(it ? m[2].replace(/[.\u00a0 ]/g, "").replace(",", ".") : m[2].replace(/,/g, "")); if (Number.isFinite(n)) return `<c ${rif}${m[4] ? ' s="2"' : ""}><v>${m[4] ? n / 100 : n}</v></c>` }
    return `<c ${rif} t="inlineStr"${testa ? ' s="1"' : ""}><is><t xml:space="preserve">${x(t)}</t></is></c>`;
  };
  const fogli = T.slice(0, 30).map(r => { const nc = Math.max(...r.map(v => v.length)), largo = Array.from({ length: nc }, (_, j) => Math.min(60, Math.max(8, ...r.map(v => piano(v[j] || "").length + 2))));
    return `${DICH}<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews><cols>${largo.map((w, j) => `<col min="${j + 1}" max="${j + 1}" width="${w}" customWidth="1"/>`).join("")}</cols><sheetData>${r.map((v, i) => `<row r="${i + 1}">${v.map((k, j) => cella(k, i, j, i === 0 && r.length > 1)).join("")}</row>`).join("")}</sheetData></worksheet>` });
  return new Blob([zip([
    ["[Content_Types].xml", `${DICH}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>${fogli.map((_, i) => `<Override PartName="/xl/worksheets/sheet${i + 1}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>`).join("")}</Types>`],
    ["_rels/.rels", `${DICH}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>`],
    ["xl/workbook.xml", `${DICH}<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets>${fogli.map((_, i) => `<sheet name="${fogli.length > 1 ? "Tabella " + (i + 1) : "Foglio1"}" sheetId="${i + 1}" r:id="rId${i + 1}"/>`).join("")}</sheets><calcPr fullCalcOnLoad="1"/></workbook>`],
    ["xl/_rels/workbook.xml.rels", `${DICH}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">${fogli.map((_, i) => `<Relationship Id="rId${i + 1}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet${i + 1}.xml"/>`).join("")}<Relationship Id="rId${fogli.length + 1}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>`],
    ["xl/styles.xml", `${DICH}<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="3"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/><xf numFmtId="10" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/></cellXfs></styleSheet>`],
    ...fogli.map((f, i) => [`xl/worksheets/sheet${i + 1}.xml`, f]),
  ])], { type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" });
}

/** Presentazione (.pptx): una diapositiva per ogni titolo, con i punti sotto. */
export function diapositive(markdown, titolo = "Presentazione") {
  const D = []; let ora = null; const nuova = t => { ora = { t, r: [] }; D.push(ora) };
  for (const b of blocchi(markdown)) {
    if (b.t === "titolo" && b.l <= 3) nuova(piano(b.x)); else if (b.t === "riga") ora = null;
    else { if (!ora) nuova(D.length ? "" : titolo); if (b.t === "titolo") ora.r.push({ x: piano(b.x), g: 1 }); else if (b.t === "voce") ora.r.push({ x: piano(b.x), liv: b.liv, p: 1 }); else if (b.t === "tabella") b.r.forEach((r, k) => ora.r.push({ x: r.map(piano).join("   ·   "), g: !k })); else if (b.t === "codice") b.x.split("\n").slice(0, 12).forEach(r => ora.r.push({ x: r, m: 1 })); else if (b.x) ora.r.push({ x: piano(b.x) }) }
  }
  if (!D.length) nuova(titolo);
  // Troppe righe non entrano: la diapositiva continua nella successiva.
  const peso = r => Math.max(1, Math.ceil(r.x.length / 70)), S = [];
  for (const d of D) { let p = [], n = 0, k = 0; for (const r of d.r) { if (n + peso(r) > 9 && p.length) { S.push({ t: d.t + (k++ ? " (segue)" : ""), r: p }); p = []; n = 0 } p.push(r); n += peso(r) } S.push({ t: d.t + (k ? " (segue)" : ""), r: p }) }
  return S.slice(0, 200);
}
export function pptx(markdown, titolo = "Presentazione") {
  const S = diapositive(markdown, titolo), W = 12192000, H = 6858000, A = 'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"';
  const REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships", rels = v => `${DICH}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">${v.map(([t, d], i) => `<Relationship Id="rId${i + 1}" Type="${REL}/${t}" Target="${d}"/>`).join("")}</Relationships>`;
  const albero = dentro => `<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>${dentro}</p:spTree></p:cSld>`;
  const cassa = (id, nome, x0, y0, w, h, par, anc = "t") => `<p:sp><p:nvSpPr><p:cNvPr id="${id}" name="${nome}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="${x0}" y="${y0}"/><a:ext cx="${w}" cy="${h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0" anchor="${anc}"><a:normAutofit/></a:bodyPr><a:lstStyle/>${par}</p:txBody></p:sp>`;
  const riga = (t, sz, o = {}) => `<a:p><a:pPr${o.liv !== undefined ? ` marL="${342900 + o.liv * 342900}" indent="-342900"` : ""}${o.centro ? ' algn="ctr"' : ""}><a:spcBef><a:spcPts val="${o.spazio ?? 600}"/></a:spcBef>${o.liv !== undefined ? '<a:buFont typeface="Arial"/><a:buChar char="•"/>' : "<a:buNone/>"}</a:pPr><a:r><a:rPr lang="it-IT" sz="${sz}"${o.g ? ' b="1"' : ""} dirty="0"><a:solidFill><a:srgbClr val="${o.col || "1B2423"}"/></a:solidFill>${o.m ? '<a:latin typeface="Consolas"/>' : ""}</a:rPr><a:t>${x(t)}</a:t></a:r></a:p>`;
  const slide = (d, i) => `${DICH}<p:sld ${A}>${albero(i === 0 && !d.r.length
    ? cassa(2, "Titolo", 914400, 2286000, W - 1828800, 2286000, riga(d.t, 4800, { g: 1, centro: 1, col: "0D5C55" }), "ctr")
    : cassa(2, "Titolo", 685800, 457200, W - 1371600, 1066800, riga(d.t || " ", 3200, { g: 1, col: "0D5C55", spazio: 0 }), "ctr") + `<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="4" name="Linea"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x="685800" y="1600200"/><a:ext cx="${W - 1371600}" cy="0"/></a:xfrm><a:prstGeom prst="line"><a:avLst/></a:prstGeom><a:ln w="19050"><a:solidFill><a:srgbClr val="F0A63C"/></a:solidFill></a:ln></p:spPr></p:cxnSp>` + cassa(3, "Testo", 685800, 1828800, W - 1371600, H - 2286000, d.r.map(r => riga(r.x, r.m ? 1400 : r.liv ? 1800 : 2000, { liv: r.p ? r.liv : undefined, g: r.g, m: r.m, spazio: r.m ? 0 : 600 })).join("") || "<a:p><a:endParaRPr lang=\"it-IT\"/></a:p>"))}<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>`;
  const tema = `${DICH}<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Nostra"><a:themeElements><a:clrScheme name="Nostra"><a:dk1><a:srgbClr val="1B2423"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="0D5C55"/></a:dk2><a:lt2><a:srgbClr val="F3EFE4"/></a:lt2><a:accent1><a:srgbClr val="0D5C55"/></a:accent1><a:accent2><a:srgbClr val="F0A63C"/></a:accent2><a:accent3><a:srgbClr val="5CC4B8"/></a:accent3><a:accent4><a:srgbClr val="7A8B88"/></a:accent4><a:accent5><a:srgbClr val="C0392B"/></a:accent5><a:accent6><a:srgbClr val="1F5FA8"/></a:accent6><a:hlink><a:srgbClr val="1F5FA8"/></a:hlink><a:folHlink><a:srgbClr val="7A8B88"/></a:folHlink></a:clrScheme><a:fontScheme name="Nostra"><a:majorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme><a:fmtScheme name="Nostra"><a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="12700"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="19050"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>`;
  const fondo = '<p:bg><p:bgPr><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>';
  return new Blob([zip([
    ["[Content_Types].xml", `${DICH}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/><Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/><Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/><Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>${S.map((_, i) => `<Override PartName="/ppt/slides/slide${i + 1}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>`).join("")}</Types>`],
    ["_rels/.rels", `${DICH}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="${REL}/officeDocument" Target="ppt/presentation.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>`],
    ["docProps/core.xml", `${DICH}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>${x(titolo)}</dc:title></cp:coreProperties>`],
    ["ppt/presentation.xml", `${DICH}<p:presentation ${A}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst>${S.map((_, i) => `<p:sldId id="${256 + i}" r:id="rId${i + 3}"/>`).join("")}</p:sldIdLst><p:sldSz cx="${W}" cy="${H}"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>`],
    ["ppt/_rels/presentation.xml.rels", rels([["slideMaster", "slideMasters/slideMaster1.xml"], ["theme", "theme/theme1.xml"], ...S.map((_, i) => ["slide", `slides/slide${i + 1}.xml`])])],
    ["ppt/theme/theme1.xml", tema],
    ["ppt/slideMasters/slideMaster1.xml", `${DICH}<p:sldMaster ${A}><p:cSld>${fondo}${albero("").slice(8)}<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle><a:lvl1pPr><a:defRPr sz="3200"/></a:lvl1pPr></p:titleStyle><p:bodyStyle><a:lvl1pPr><a:defRPr sz="2000"/></a:lvl1pPr></p:bodyStyle><p:otherStyle><a:lvl1pPr><a:defRPr sz="1800"/></a:lvl1pPr></p:otherStyle></p:txStyles></p:sldMaster>`],
    ["ppt/slideMasters/_rels/slideMaster1.xml.rels", rels([["slideLayout", "../slideLayouts/slideLayout1.xml"], ["theme", "../theme/theme1.xml"]])],
    ["ppt/slideLayouts/slideLayout1.xml", `${DICH}<p:sldLayout ${A} type="blank" preserve="1"><p:cSld name="Vuota">${albero("").slice(8)}<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>`],
    ["ppt/slideLayouts/_rels/slideLayout1.xml.rels", rels([["slideMaster", "../slideMasters/slideMaster1.xml"]])],
    ...S.flatMap((d, i) => [[`ppt/slides/slide${i + 1}.xml`, slide(d, i)], [`ppt/slides/_rels/slide${i + 1}.xml.rels`, rels([["slideLayout", "../slideLayouts/slideLayout1.xml"]])]]),
  ])], { type: "application/vnd.openxmlformats-officedocument.presentationml.presentation" });
}
