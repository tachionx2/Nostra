// I laboratori girano in un riquadro isolato: niente accesso a chat, file o rete.
export const base = new URL("..", import.meta.url).href;
export const manda = (m, t) => parent.postMessage(m, "*", t || []);
export const attendi = f => { addEventListener("message", e => { if (e.source === parent) f(e.data) }); manda({ pronto: true }) };
export const operaio = codice => new Worker("data:text/javascript," + encodeURIComponent(codice), { type: "module" }) // un blob: qui non e' ammesso;
