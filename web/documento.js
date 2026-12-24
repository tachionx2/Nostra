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
