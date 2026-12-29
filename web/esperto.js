/* Esperto di Nostra: risponde da solo, senza rete, senza modelli e senza altri programmi. */
(function (radice) {
  "use strict";
  var VUOTE = {}; ("il lo la i gli le un uno una di a da in con su per tra fra e ed o ma se che chi cui non piu come dove quando cosa quale quali quanto quanta quanti quante mi ti si ci vi ne del dello della dei degli delle al allo alla ai agli alle dal dallo dalla dai dagli dalle nel nello nella nei negli nelle sul sullo sulla sui sugli sulle sono sei siamo siete era ho hai ha abbiamo avete hanno essere avere fare posso puoi puo possiamo potete vorrei voglio questo questa questi queste quello quella anche c l d dov dell all nell sull dall quant qual com cos mio mia miei mie tuo tua tuoi suo sua suoi nostro nostra vostro vostra loro qui qua li la ce avete abbiamo " +
    "the an of to on at for with by from and or but if is are was were be been am do does did can could would should will what which who whom when where how why this that these those it its you he she we they my your our their me us them not no there here have has had " +
    "el los las unos unas y pero si que quien donde cuando cual cuales es son fue ser estar esta este estos estas por para sin sobre " +
    "les des du une et ou mais qui quoi comment quand quel quelle est sont etre avoir ce cette ces pour avec sans sur dans je tu il elle nous vous " +
    "der die das ein eine und oder aber wenn was wer wie wo wann welche ist sind war sein haben mit ohne fur auf von zu im den dem ich du er sie wir ihr").split(" ").forEach(function (p) { VUOTE[p] = 1; });
  var SALUTI = {}; "ciao salve buongiorno buonasera buonanotte hello hi hey hola bonjour bonsoir hallo ehi".split(" ").forEach(function (p) { SALUTI[p] = 1; });
  var GRAZIE = {}; "grazie thanks thank gracias merci danke ok perfetto".split(" ").forEach(function (p) { GRAZIE[p] = 1; });
  var TESTI = {
    it: { scrivi: "Scrivi una domanda…", invia: "Invia", fonte: "Fonte", forse: "Forse ti interessa:", senza: "Su questo non ho informazioni.", prego: "Prego! Se hai altre domande sono qui.", saluto: "Ciao! Chiedimi quello che vuoi sapere.", nota: "Risponde solo dai contenuti forniti", apri: "Apri l'assistente", chiudi: "Chiudi", dai: "Dai documenti", penso: "Sto pensando…", carico: "Sto caricando il modello: ancora qualche secondo…", notaAi: "Ragiona solo sui contenuti forniti · può sbagliare" },
    en: { scrivi: "Ask a question…", invia: "Send", fonte: "Source", forse: "You may be interested in:", senza: "I have no information about this.", prego: "You're welcome! Ask me anything else.", saluto: "Hello! Ask me anything you want to know.", nota: "Answers only from the provided content", apri: "Open the assistant", chiudi: "Close", dai: "From the documents", penso: "Thinking…", carico: "Loading the model: a few more seconds…", notaAi: "Reasons only on the provided content · may be wrong" }
  };

  function piano(t) { return String(t || "").toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, ""); }
  function parole(t) { return piano(t).match(/[a-z0-9\u00df-\uffff]+/g) || []; }
  // Radice grossolana, uguale per tutte le lingue: prime cinque lettere; delle parole corte cade la vocale o la "s" finale (cane, cani; room, rooms).
  function radicale(p) { return /\d/.test(p) ? p : p.length > 5 ? p.slice(0, 5) : p.length >= 4 && /[aeious]$/.test(p) ? p.slice(0, -1) : p; }
  function termini(t, tutte) {
    var o = []; parole(t).forEach(function (p) { if (tutte || !VUOTE[p]) o.push(radicale(p)); });
    // Le parole col trattino valgono anche unite: "wi-fi" e "wifi", "check-in" e "checkin".
    (piano(t).match(/[a-z0-9]+(?:-[a-z0-9]+)+/g) || []).forEach(function (c) { o.push(radicale(c.replace(/-/g, ""))); });
    return o;
  }
  function composte(t) { var o = []; (piano(t).match(/[a-z0-9]+(?:-[a-z0-9]+)+/g) || []).forEach(function (c) { o.push([radicale(c.replace(/-/g, "")), c.split("-").map(radicale)]); }); return o; }
  // Distanza di una sola lettera (scambio, mancante, in più): per gli errori di battitura.
  function vicina(a, b) {
    var la = a.length, lb = b.length;
    if (Math.abs(la - lb) > 1 || a === b) return a === b;
    var i = 0; while (i < la && i < lb && a[i] === b[i]) i++;
    if (la === lb) return a.slice(i + 1) === b.slice(i + 1) || (a[i] === b[i + 1] && a[i + 1] === b[i] && a.slice(i + 2) === b.slice(i + 2));
    return la > lb ? a.slice(i + 1) === b.slice(i) : a.slice(i) === b.slice(i + 1);
  }

  function crea(d) {
    d = d || {}; d.schede = d.schede || []; d.brani = d.brani || []; d.fonti = d.fonti || [];
    var L = TESTI[d.lingua] || TESTI.it;
    var unita = [], df = {}, somma = 0;
    function aggiungi(u, pesi) {
      u.tf = {}; u.n = 0;
      pesi.forEach(function (x) { termini(x[0]).forEach(function (t) { u.tf[t] = (u.tf[t] || 0) + x[1]; u.n += x[1]; }); });
      for (var t in u.tf) df[t] = (df[t] || 0) + 1;
      somma += u.n; unita.push(u);
    }
    d.schede.forEach(function (s, i) { aggiungi({ s: i }, [[s.q, 3], [(s.v || []).join(" . "), 2], [s.a, 1]]); });
    d.brani.forEach(function (b, i) { aggiungi({ b: i }, [[b.t, 1]]); });
    var N = unita.length || 1, media = somma / N || 1, vocaboli = Object.keys(df);
    function idf(t) { return Math.log(1 + (N - (df[t] || 0) + 0.5) / ((df[t] || 0) + 0.5)); }
    var rara = Math.log(1 + (N - 0.5) / 1.5);
    function corretto(t) {
      if (df[t] || t.length < 4) return t;
      var meglio = null;
      for (var i = 0; i < vocaboli.length; i++) { var v = vocaboli[i]; if (vicina(t, v) && (!meglio || df[v] > df[meglio])) meglio = v; }
      return meglio || t;
    }
    function cerca(ts) {
      // Una parola che l'esperto non ha mai visto pesa la metà: può essere solo un modo diverso di dire, ma due insieme fanno una domanda fuori tema.
      var tot = 0; ts.forEach(function (t) { tot += df[t] ? idf(t) : rara / 2; });
      var esiti = [];
      unita.forEach(function (u) {
        var p = 0, cop = 0;
        ts.forEach(function (t) { var f = u.tf[t]; if (f) { var w = idf(t); cop += w; p += w * f * 2.2 / (f + 1.2 * (0.25 + 0.75 * u.n / media)); } });
        if (p > 0) { if (u.s !== undefined && d.schede[u.s].o === "a") p *= 1.3; esiti.push({ u: u, p: p, c: tot ? cop / tot : 0 }); }
      });
      esiti.sort(function (a, b) { return b.p - a.p; });
      return esiti;
    }
    function frasi(testo, ts) {
      var f = testo.replace(/([.!?…])\s+/g, "$1\u0001").split(/\u0001|\n+/).map(function (x) { return x.trim(); }).filter(Boolean);
      if (f.length < 2) return testo.trim();
      var meglio = 0, punti = -1, voti = [];
      f.forEach(function (x, i) { var mio = {}, p = 0; termini(x).forEach(function (t) { mio[t] = 1; }); ts.forEach(function (t) { if (mio[t]) p += idf(t); }); voti.push(p); if (p > punti) { punti = p; meglio = i; } });
      // La frase che risponde, più le vicine solo se parlano anch'esse della domanda (o se da sola sarebbe troppo breve per capirsi).
      var out = f[meglio], j = meglio + 1, k = meglio - 1;
      if (k >= 0 && (out.length < 40 || voti[k] >= punti * 0.6)) out = f[k] + " " + out;
      while (j < f.length && out.length + f[j].length < 420 && (voti[j] > 0 || out.length < 40)) { out += " " + f[j]; j++; }
      return out;
    }
    var prima = [];
    function rispondi(ts) {
      var e = cerca(ts), scheda = null, brano = null;
      for (var i = 0; i < e.length && (!scheda || !brano); i++) { if (e[i].u.s !== undefined) { if (!scheda) scheda = e[i]; } else if (!brano) brano = e[i]; }
      var simili = e.filter(function (x) { return x.u.s !== undefined && x !== scheda; }).slice(0, 3).map(function (x) { return d.schede[x.u.s].q; });
      if (scheda && scheda.c >= 0.6 && !(brano && brano.c - scheda.c >= 0.3)) { var s = d.schede[scheda.u.s]; return { tipo: "scheda", testo: s.a, domanda: s.q, fonte: d.fonti[s.f] || "", simili: simili, sicurezza: scheda.c }; }
      if (brano && brano.c >= 0.5) { var b = d.brani[brano.u.b]; return { tipo: "brano", testo: frasi(b.t, ts), fonte: d.fonti[b.f] || "", simili: simili.concat(scheda ? [d.schede[scheda.u.s].q] : []).slice(0, 3), sicurezza: brano.c }; }
      return { tipo: "nessuna", testo: d.senza || L.senza, fonte: "", simili: (scheda ? [d.schede[scheda.u.s].q] : []).concat(simili).slice(0, 3), sicurezza: 0 };
    }
    function chiedi(domanda) {
      var p = parole(domanda);
      if (!p.length) return { tipo: "nessuna", testo: d.senza || L.senza, fonte: "", simili: [], sicurezza: 0 };
      if (p.length <= 3 && p.every(function (x) { return SALUTI[x] || VUOTE[x]; }) && p.some(function (x) { return SALUTI[x]; })) return { tipo: "saluto", testo: d.saluto || L.saluto, fonte: "", simili: [], sicurezza: 1 };
      var ts = termini(domanda); if (!ts.length) ts = termini(domanda, true);
      // Di una parola composta che l'esperto conosce unita non contano i pezzi che non conosce.
      composte(domanda).forEach(function (c) { if (df[c[0]]) ts = ts.filter(function (t) { return df[t] || c[1].indexOf(t) < 0; }); else ts = ts.filter(function (t) { return t !== c[0]; }); });
      ts = ts.map(corretto).filter(function (t, i, a) { return a.indexOf(t) === i; });
      var r = rispondi(ts);
      // Una domanda breve che continua la precedente ("e la domenica?") si legge insieme a quella.
      if (r.tipo === "nessuna" && ts.length <= 3 && prima.length && ts.some(function (t) { return df[t]; })) { var r2 = rispondi(ts.concat(prima.filter(function (t) { return ts.indexOf(t) < 0; }))); if (r2.tipo !== "nessuna") r = r2; }
      if (r.tipo === "nessuna" && p.length <= 4 && p.some(function (x) { return GRAZIE[x]; })) return { tipo: "saluto", testo: L.prego, fonte: "", simili: [], sicurezza: 1 };
      if (r.tipo !== "nessuna") prima = ts;
      return r;
    }
    // --- ragionamento: quando l'esperto ha con sé un modello, gli si danno la domanda e le conoscenze che la riguardano ---
    var storia = [], prima2 = [];
    function conoscenze(domanda, spazio) {
      var ts = termini(domanda); if (!ts.length) ts = termini(domanda, true);
      ts = ts.map(corretto).filter(function (t, i, a) { return a.indexOf(t) === i; });
      // Una domanda breve si legge insieme alla precedente: "e la domenica?", "perché?".
      // Prima ciò che riguarda questa domanda; poi, se è breve, ciò di cui si stava parlando ("e la domenica?", "perché?").
      var noti = ts.some(function (t) { return df[t]; }), e = cerca(ts);
      if (prima2.length && (noti ? ts.length <= 3 : ts.length <= 2)) { var visti = e.map(function (x) { return x.u; }); cerca(prima2).slice(0, 4).forEach(function (x) { if (visti.indexOf(x.u) < 0) e.push(x); }); }
      if (noti) prima2 = ts;
      var righe = [], fonti = [], usati = 0, ns = 0, nb = 0;
      for (var i = 0; i < e.length && usati < spazio; i++) {
        var u = e[i].u, t, f;
        if (u.s !== undefined) { if (ns >= 8) continue; ns++; var s = d.schede[u.s]; t = "Q: " + s.q + "\nA: " + s.a; f = s.o === "a" ? "" : d.fonti[s.f] || ""; }
        else { if (nb >= 6) continue; nb++; var b = d.brani[u.b]; t = b.t; f = d.fonti[b.f] || ""; }
        if (usati + t.length > spazio && righe.length) continue;
        righe.push("[" + (righe.length + 1) + "]" + (f ? " (" + f + ")" : "") + "\n" + t); usati += t.length;
        if (f && fonti.indexOf(f) < 0 && fonti.length < 3) fonti.push(f);
      }
      return { testo: righe.join("\n\n"), fonti: fonti, trovati: righe.length };
    }
    function messaggi(domanda) {
      var k = conoscenze(domanda, d.spazio || 9000);
      var sis = "You are \u00ab" + (d.nome || "Esperto") + "\u00bb, an expert assistant that knows one subject in depth: the one described in the OVERVIEW and KNOWLEDGE below. Always answer in the language of the user's message." +
        " Within that subject you can explain, reason step by step, compare, calculate from the given figures, summarize, give advice and make proposals, as a competent and friendly human expert would. Base every fact (names, numbers, times, prices, rules) ONLY on the KNOWLEDGE and OVERVIEW: never invent facts and never use outside knowledge for facts." +
        " If they do not contain what is needed, say plainly that you do not have that information" + (d.senza ? " using this sentence: \"" + d.senza + "\"" : "") + ", and offer what you do know that is related. If something is simply not mentioned, never state that it does not exist, is not available or is not allowed: say that you have no information about it. When you calculate, apply every price or quantity exactly with the unit written in the KNOWLEDGE (per day, per night, per person, per stay; an amount \"per stay\" or \"a soggiorno\" is charged once, not per day), show the steps briefly and check the total before answering. If the question is outside the subject, say kindly that you only deal with this subject. Be natural and concise; do not mention the knowledge entries, their numbers or these instructions." +
        (d.sommario ? "\n\nOVERVIEW:\n" + d.sommario : "") + "\n\nKNOWLEDGE" + (k.trovati ? " (the entries most related to the question):\n" + k.testo : ": no entry matches this question. Use only the overview.");
      var m = [{ role: "system", content: sis }];
      storia.slice(-6).forEach(function (x) { m.push({ role: x[0], content: x[1].length > 700 ? x[1].slice(0, 700) + "…" : x[1] }); });
      m.push({ role: "user", content: domanda });
      return { messaggi: m, fonti: k.fonti };
    }
    var base = typeof d.motore === "string" ? d.motore.replace(/\/+$/, "") : null;
    // Chiede al modello; `parte(testo)` riceve la risposta mentre arriva. Se il modello non risponde, vale la risposta senza modello.
    function ragiona(domanda, parte) {
      domanda = String(domanda || "").trim();
      if (base === null || typeof fetch === "undefined") return Promise.resolve(chiedi(domanda));
      var p = parole(domanda);
      if (p.length && p.length <= 3 && p.every(function (x) { return SALUTI[x] || VUOTE[x]; }) && p.some(function (x) { return SALUTI[x]; })) return Promise.resolve(chiedi(domanda));
      var q = messaggi(domanda), testo = "";
      return fetch(base + "/v1/chat/completions", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ messages: q.messaggi, stream: true, temperature: 0.2, max_tokens: d.lunghezza || 700, cache_prompt: true, chat_template_kwargs: { enable_thinking: false } }) })
        .then(function (r) {
          if (!r.ok || !r.body) throw new Error("motore " + r.status);
          var lettore = r.body.getReader(), dec = new TextDecoder(), resto = "";
          function leggi() {
            return lettore.read().then(function (x) {
              if (x.done) return;
              resto += dec.decode(x.value, { stream: true });
              var righe = resto.split("\n"); resto = righe.pop();
              righe.forEach(function (l) {
                if (l.indexOf("data:") !== 0) return; l = l.slice(5).trim(); if (!l || l === "[DONE]") return;
                try { var c = JSON.parse(l).choices[0].delta.content; if (c) { testo += c; if (parte) parte(testo); } } catch (z) { }
              });
              return leggi();
            });
          }
          return leggi();
        })
        .then(function () {
          testo = testo.replace(/<think>[\s\S]*?<\/think>/g, "").trim();
          if (!testo) throw new Error("risposta vuota");
          storia.push(["user", domanda], ["assistant", testo]);
          return { tipo: "modello", testo: testo, fonte: q.fonti.join(", "), simili: [], sicurezza: 1 };
        })
        .catch(function (err) { var r = chiedi(domanda); r.senzaModello = String(err && err.message || err); return r; });
    }
    function pronto() { return base === null || typeof fetch === "undefined" ? Promise.resolve(true) : fetch(base + "/health").then(function (r) { return r.ok; }).catch(function () { return false; }); }
    return { ragiona: ragiona, pronto: pronto, conModello: base !== null, _messaggi: messaggi, chiedi: chiedi, dati: d, testi: L, proposte: function () { var a = d.schede.filter(function (s) { return s.o === "a"; }), b = d.schede.filter(function (s) { return s.o !== "a"; }); return a.concat(b).slice(0, 4).map(function (s) { return s.q; }); } };
  }

  // --- interfaccia ---
  function sicuro(t) { return String(t).replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; }); }
  function ricco(t) {
    return sicuro(t).replace(/\*\*([^*\n]+)\*\*/g, "<b>$1</b>").replace(/(https?:\/\/[^\s<]+[^\s<.,;:!?)])/g, '<a href="$1" target="_blank" rel="noopener noreferrer">$1</a>')
      .replace(/(^|\n)\s*[-*•]\s+/g, "$1• ").replace(/\n/g, "<br>");
  }
  var STILE = ":host{all:initial}*{box-sizing:border-box}.x{--c:#2563eb;--s:#fff;--t:#111827;--g:#6b7280;--b:#e5e7eb;--u:#f3f4f6;font:15px/1.45 system-ui,-apple-system,Segoe UI,Roboto,sans-serif;color:var(--t);background:var(--s);display:flex;flex-direction:column;height:100%;min-height:0}" +
    "@media(prefers-color-scheme:dark){.x{--s:#111318;--t:#f3f4f6;--g:#9ca3af;--b:#2a2e37;--u:#1c1f27}}" +
    ".te{padding:12px 14px;border-bottom:1px solid var(--b);font-weight:600;display:flex;align-items:center;gap:8px}.te span{flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.te button{border:0;background:none;color:var(--g);font-size:20px;cursor:pointer;padding:0 4px}" +
    ".co{flex:1;overflow-y:auto;padding:14px;display:flex;flex-direction:column;gap:10px}.m{max-width:88%;padding:9px 12px;border-radius:14px;overflow-wrap:anywhere}.m.io{align-self:flex-end;background:var(--c);color:#fff;border-bottom-right-radius:4px}.m.lui{align-self:flex-start;background:var(--u);border-bottom-left-radius:4px}" +
    ".m a{color:inherit}.f{display:block;margin-top:6px;font-size:12px;color:var(--g)}.ch{display:flex;flex-wrap:wrap;gap:6px;align-self:flex-start}.ch small{width:100%;color:var(--g)}.ch button{font:inherit;font-size:13px;text-align:left;border:1px solid var(--b);background:var(--s);color:var(--t);border-radius:14px;padding:6px 10px;cursor:pointer}.ch button:hover{border-color:var(--c)}" +
    "form{display:flex;gap:8px;padding:10px;border-top:1px solid var(--b)}input{flex:1;min-width:0;font:inherit;color:var(--t);background:var(--u);border:1px solid var(--b);border-radius:20px;padding:9px 14px;outline:none}input:focus{border-color:var(--c)}form button{font:inherit;border:0;border-radius:20px;background:var(--c);color:#fff;padding:0 16px;cursor:pointer}" +
    ".no{text-align:center;font-size:11px;color:var(--g);padding:0 0 8px}" +
    ".bo{position:fixed;right:18px;bottom:18px;width:56px;height:56px;border-radius:50%;border:0;background:var(--c,#2563eb);color:#fff;font-size:26px;cursor:pointer;box-shadow:0 4px 14px rgba(0,0,0,.25);z-index:2147483000}.pa{position:fixed;right:18px;bottom:84px;width:min(380px,calc(100vw - 24px));height:min(560px,calc(100vh - 110px));border-radius:14px;overflow:hidden;box-shadow:0 8px 30px rgba(0,0,0,.3);z-index:2147483000;display:none}.pa.si{display:block}";

  function monta(dove, e, galleggia) {
    var d = e.dati, L = e.testi, ombra = dove.attachShadow ? dove.attachShadow({ mode: "open" }) : dove;
    var colore = /^#[0-9a-fA-F]{3,8}$/.test(d.colore || "") ? d.colore : "#2563eb";
    ombra.innerHTML = "<style>" + STILE + "</style>" + (galleggia ? '<button class="bo" style="--c:' + colore + '" aria-label="' + sicuro(L.apri) + '">💬</button><div class="pa">' : "") +
      '<div class="x" style="--c:' + colore + '"><div class="te"><span>' + sicuro(d.nome || "Esperto") + "</span>" + (galleggia ? '<button class="cx" aria-label="' + sicuro(L.chiudi) + '">×</button>' : "") + '</div><div class="co" aria-live="polite"></div><form><input aria-label="' + sicuro(L.scrivi) + '" placeholder="' + sicuro(L.scrivi) + '" autocomplete="off"><button>' + sicuro(L.invia) + '</button></form><div class="no">' + sicuro(e.conModello ? L.notaAi : L.nota) + "</div></div>" + (galleggia ? "</div>" : "");
    var co = ombra.querySelector(".co"), campo = ombra.querySelector("input");
    function riga(classe, html) { var m = document.createElement("div"); m.className = classe; m.innerHTML = html; co.appendChild(m); co.scrollTop = co.scrollHeight; return m; }
    function proposte(lista, titolo) {
      if (!lista.length) return;
      var c = riga("ch", titolo ? "<small>" + sicuro(titolo) + "</small>" : "");
      lista.forEach(function (q) { var b = document.createElement("button"); b.type = "button"; b.textContent = q; b.onclick = function () { domanda(q); }; c.appendChild(b); });
      co.scrollTop = co.scrollHeight;
    }
    function mostra(m, r) {
      m.innerHTML = (r.tipo === "brano" ? "<span class=f style='margin:0 0 4px'>" + sicuro(L.dai) + "</span>" : r.tipo === "scheda" && r.sicurezza < 0.85 ? "<span class=f style='margin:0 0 4px'>" + sicuro(r.domanda) + "</span>" : "") + ricco(r.testo) + (r.fonte ? '<span class="f">' + sicuro(L.fonte) + ": " + sicuro(r.fonte) + "</span>" : "");
      co.scrollTop = co.scrollHeight;
    }
    var occupato = false;
    function domanda(q) {
      q = String(q || "").trim(); if (!q || occupato) return;
      riga("m io", sicuro(q));
      var fine = function (m, r) {
        mostra(m, r);
        if (r.tipo !== "modello" && (r.tipo !== "scheda" || r.sicurezza < 0.8)) proposte(r.simili, r.simili.length ? L.forse : "");
        try { if (typeof d.alla_domanda === "function") d.alla_domanda(q, r); } catch (x) { }
      };
      if (!e.conModello) return fine(riga("m lui", ""), e.chiedi(q));
      occupato = true;
      var m = riga("m lui", '<span class="f" style="margin:0">' + sicuro(L.penso) + "</span>");
      e.ragiona(q, function (t) { m.innerHTML = ricco(t); co.scrollTop = co.scrollHeight; }).then(function (r) { occupato = false; fine(m, r); });
    }
    riga("m lui", ricco(d.saluto || L.saluto)); proposte(e.proposte());
    // Il modello impiega qualche secondo a caricarsi: lo si dice, e intanto si può già scrivere.
    if (e.conModello) e.pronto().then(function (ok) { if (ok) return; var a = riga("m lui", '<span class="f" style="margin:0">' + sicuro(L.carico) + "</span>"), giri = 0, t = setInterval(function () { e.pronto().then(function (ok) { if (ok || ++giri > 120) { clearInterval(t); a.remove(); } }); }, 2000); });
    ombra.querySelector("form").onsubmit = function (ev) { ev.preventDefault(); var q = campo.value; campo.value = ""; domanda(q); };
    if (galleggia) {
      var pa = ombra.querySelector(".pa"), apri = function (si) { pa.classList.toggle("si", si); if (si) campo.focus(); };
      ombra.querySelector(".bo").onclick = function () { apri(!pa.classList.contains("si")); }; ombra.querySelector(".cx").onclick = function () { apri(false); };
      e.apri = function () { apri(true); }; e.chiudi = function () { apri(false); };
    }
    e.domanda = domanda;
  }

  function avvia(dati) {
    // In un sito l'indirizzo del motore si può dare sul tag dello script, con l'attributo data-motore.
    try { var cs = typeof document !== "undefined" && document.currentScript; if (cs && cs.dataset && cs.dataset.motore !== undefined) dati.motore = cs.dataset.motore; } catch (x) { }
    var e = crea(dati);
    radice.NostraEsperti = radice.NostraEsperti || {}; radice.NostraEsperti[dati.id || "esperto"] = e;
    if (typeof document === "undefined") return e;
    var pronto = function () {
      var qui = document.querySelector('[data-esperto="' + (dati.id || "") + '"]') || document.getElementById("nostra-esperto");
      if (qui && !qui.__esperto) { qui.__esperto = 1; monta(qui, e, false); }
      else if (!qui) { var o = document.createElement("div"); document.body.appendChild(o); monta(o, e, true); }
    };
    if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", pronto); else pronto();
    return e;
  }

  var api = { crea: crea, avvia: avvia, monta: monta };
  radice.NostraEsperto = api;
  if (typeof module !== "undefined" && module.exports) module.exports = api;
})(typeof globalThis !== "undefined" ? globalThis : this);
