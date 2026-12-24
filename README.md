# Nostra

La tua AI, a casa tua, ovunque sei. Nostra fa girare modelli aperti sul tuo PC Windows e si usa dal PC o dal telefono Android, senza account e senza servizi AI esterni.

## Cosa fa

- **Chat e progetti** con istruzioni, documenti e risposte approvate, anche per assistenza clienti e FAQ, con citazione delle fonti.
- **Tutto automatico**: scrivi cosa ti serve e Nostra sceglie modello, fonti e strumenti, crea il progetto, prova il risultato e corregge gli errori.
- **Ricerca** in rete, notizie, pagine indicate e articoli scientifici ad accesso aperto (arXiv, Europe PMC/PubMed, OpenAlex, Semantic Scholar, Crossref, DOAJ).
- **Codice**: app web e giochi da provare subito, app Android con APK costruito su GitHub, pubblicazione su Netlify.
- **Scienza**: calcoli Python eseguiti davvero (numpy, scipy, sympy, matplotlib) con una libreria di formule verificate per ottica, fotonica, plasmonica, plasmi, astrofisica, chimica e meccanica.
- **CAD e 3D**: pezzi parametrici con esportazione STEP, STL, GLB, OBJ; modelli 3D da un'immagine.
- **Immagini e video** con modelli aperti.
- **Musica**: brani da ascoltare e scaricare in MIDI e WAV. **Documenti**: ogni risposta lunga si scarica in Word.
- **Più persone**: ogni utente ha i propri dati; il proprietario decide modelli, limiti e permessi.
- **Quattro modi dal telefono**: PC collegato, modello sul telefono anche senza rete, servizio in rete scelto da te, oppure automatico tra PC e telefono.
- **Articoli dal DOI**: trova, legge e cita la copia gratuita e legale, se esiste.

## Installazione

1. Scarica **Nostra.exe** dalla pagina [Releases](../../releases/latest) e aprilo.
2. In **Modelli** installa un modello.
3. Installa l'**APK** sul telefono e inquadra il codice da **Impostazioni → Collega un telefono**.

## Collegamento

Telefono e PC si parlano cifrati da un capo all'altro (QUIC, TLS 1.3, libreria [iroh](https://github.com/n0-computer/iroh)). All'inizio usa i server pubblici di iroh per far incontrare i dispositivi e, se una rete blocca il collegamento diretto, per inoltrare dati che restano cifrati. In **Impostazioni** si può usare un ripetitore proprio o nessun aiuto esterno (porta UDP 47800).

## Struttura

| Cartella | Contenuto |
| --- | --- |
| `core` | Il cuore: utenti, chat, coda, motori, documenti, rete |
| `server` | Programma per PC |
| `jni`, `android` | App Android |
| `web` | Interfaccia comune e laboratori isolati |
| `scripts` | Catalogo dei modelli, librerie e prove |

## Componenti

llama.cpp, stable-diffusion.cpp, trellis.cpp, iroh, KaTeX, three.js, replicad (MIT o Apache 2.0); Pyodide (MPL 2.0); OpenCascade (LGPL 2.1, file separato). Ogni modello ha la propria licenza, indicata nell'app.

Codice visibile, tutti i diritti riservati.
