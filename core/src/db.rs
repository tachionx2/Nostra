use anyhow::Result;
use rusqlite::{types::ValueRef, Connection, ToSql};
use serde_json::{Map, Value};
use std::{path::Path, sync::Mutex};

pub struct Db(Mutex<Connection>);

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS utenti(id TEXT PRIMARY KEY, nome TEXT NOT NULL, ruolo TEXT NOT NULL, attivo INTEGER NOT NULL DEFAULT 1, limite INTEGER, energia INTEGER NOT NULL DEFAULT 0, creato INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS dispositivi(id TEXT PRIMARY KEY, utente TEXT NOT NULL REFERENCES utenti(id) ON DELETE CASCADE, nome TEXT NOT NULL, creato INTEGER NOT NULL, visto INTEGER);
CREATE TABLE IF NOT EXISTS inviti(hash TEXT PRIMARY KEY, utente TEXT NOT NULL REFERENCES utenti(id) ON DELETE CASCADE, scade INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS progetti(id TEXT PRIMARY KEY, utente TEXT NOT NULL REFERENCES utenti(id) ON DELETE CASCADE, nome TEXT NOT NULL, istruzioni TEXT NOT NULL DEFAULT '', modello TEXT, tipo TEXT NOT NULL DEFAULT 'chat', solo_documenti INTEGER NOT NULL DEFAULT 0, condiviso INTEGER NOT NULL DEFAULT 0, extra TEXT NOT NULL DEFAULT '{}', creato INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS conversazioni(id TEXT PRIMARY KEY, utente TEXT NOT NULL REFERENCES utenti(id) ON DELETE CASCADE, progetto TEXT REFERENCES progetti(id) ON DELETE CASCADE, titolo TEXT NOT NULL, creato INTEGER NOT NULL, aggiornato INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS messaggi(id INTEGER PRIMARY KEY AUTOINCREMENT, conv TEXT NOT NULL REFERENCES conversazioni(id) ON DELETE CASCADE, ruolo TEXT NOT NULL, testo TEXT NOT NULL, stato TEXT NOT NULL DEFAULT 'ok', modello TEXT, fonti TEXT, file TEXT, creato INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS mess_conv ON messaggi(conv);
CREATE TABLE IF NOT EXISTS documenti(id TEXT PRIMARY KEY, progetto TEXT NOT NULL REFERENCES progetti(id) ON DELETE CASCADE, nome TEXT NOT NULL, tipo TEXT NOT NULL, caratteri INTEGER NOT NULL, creato INTEGER NOT NULL);
CREATE VIRTUAL TABLE IF NOT EXISTS brani USING fts5(testo, doc UNINDEXED, progetto UNINDEXED, tokenize='unicode61 remove_diacritics 2');
CREATE TABLE IF NOT EXISTS domande(id INTEGER PRIMARY KEY AUTOINCREMENT, progetto TEXT NOT NULL REFERENCES progetti(id) ON DELETE CASCADE, testo TEXT NOT NULL, creato INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS sorgenti(progetto TEXT NOT NULL REFERENCES progetti(id) ON DELETE CASCADE, percorso TEXT NOT NULL, testo TEXT NOT NULL, aggiornato INTEGER NOT NULL, PRIMARY KEY(progetto, percorso));
CREATE TABLE IF NOT EXISTS file(id TEXT PRIMARY KEY, utente TEXT NOT NULL REFERENCES utenti(id) ON DELETE CASCADE, nome TEXT NOT NULL, mime TEXT NOT NULL, byte INTEGER NOT NULL, creato INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS legami(di TEXT NOT NULL, tipo TEXT NOT NULL, id TEXT NOT NULL, creato INTEGER NOT NULL, PRIMARY KEY(di, id));
CREATE TABLE IF NOT EXISTS esperto_schede(id INTEGER PRIMARY KEY AUTOINCREMENT, di TEXT NOT NULL, domanda TEXT NOT NULL, varianti TEXT NOT NULL DEFAULT '', risposta TEXT NOT NULL, fonte TEXT NOT NULL DEFAULT '', origine TEXT NOT NULL, creato INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS esperto_di ON esperto_schede(di);
CREATE TABLE IF NOT EXISTS esperto_letti(di TEXT NOT NULL, impronta TEXT NOT NULL, PRIMARY KEY(di, impronta));
CREATE TABLE IF NOT EXISTS esperti(di TEXT PRIMARY KEY, dati TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS stati(tipo TEXT NOT NULL, id TEXT NOT NULL, stato TEXT NOT NULL, quando INTEGER NOT NULL, PRIMARY KEY(tipo, id));
CREATE TABLE IF NOT EXISTS opere(id TEXT PRIMARY KEY, conv TEXT NOT NULL REFERENCES conversazioni(id) ON DELETE CASCADE, utente TEXT NOT NULL, titolo TEXT NOT NULL, tipo TEXT NOT NULL, piano TEXT NOT NULL, stato TEXT NOT NULL, creato INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS opera_parti(opera TEXT NOT NULL REFERENCES opere(id) ON DELETE CASCADE, capitolo INTEGER NOT NULL, n INTEGER NOT NULL, titolo TEXT NOT NULL, testo TEXT NOT NULL, parole INTEGER NOT NULL, PRIMARY KEY(opera, capitolo, n));
CREATE TABLE IF NOT EXISTS impostazioni(k TEXT PRIMARY KEY, v TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS disabilitati(modello TEXT PRIMARY KEY);
CREATE TABLE IF NOT EXISTS registro(id INTEGER PRIMARY KEY AUTOINCREMENT, quando INTEGER NOT NULL, chi TEXT NOT NULL, azione TEXT NOT NULL);
";

impl Db {
    pub fn apri(p: &Path) -> Result<Self> {
        let c = Connection::open(p)?;
        c.busy_timeout(std::time::Duration::from_secs(5))?;
        c.pragma_update(None, "journal_mode", "WAL")?;
        c.pragma_update(None, "foreign_keys", "ON")?;
        c.execute_batch(SCHEMA)?;
        Ok(Self(Mutex::new(c)))
    }
    pub fn fai(&self, sql: &str, p: &[&dyn ToSql]) -> Result<usize> {
        Ok(self.0.lock().unwrap().execute(sql, p)?)
    }
    /// Esegue un inserimento e restituisce il numero di riga.
    pub fn metti(&self, sql: &str, p: &[&dyn ToSql]) -> Result<i64> {
        let c = self.0.lock().unwrap();
        c.execute(sql, p)?;
        Ok(c.last_insert_rowid())
    }
    /// Più operazioni, tutte o nessuna.
    pub fn insieme<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let mut c = self.0.lock().unwrap();
        let t = c.transaction()?;
        let r = f(&t)?;
        t.commit()?;
        Ok(r)
    }
    pub fn righe(&self, sql: &str, p: &[&dyn ToSql]) -> Result<Vec<Value>> {
        let c = self.0.lock().unwrap();
        let mut s = c.prepare_cached(sql)?;
        let nomi: Vec<String> = s.column_names().iter().map(|x| x.to_string()).collect();
        let mut r = s.query(p)?;
        let mut out = vec![];
        while let Some(x) = r.next()? {
            let mut m = Map::new();
            for (i, n) in nomi.iter().enumerate() {
                let v = match x.get_ref(i)? {
                    ValueRef::Integer(k) => k.into(),
                    ValueRef::Real(k) => k.into(),
                    ValueRef::Text(k) => String::from_utf8_lossy(k).into_owned().into(),
                    _ => Value::Null,
                };
                m.insert(n.clone(), v);
            }
            out.push(Value::Object(m));
        }
        Ok(out)
    }
    pub fn riga(&self, sql: &str, p: &[&dyn ToSql]) -> Result<Option<Value>> {
        Ok(self.righe(sql, p)?.into_iter().next())
    }
    pub fn impostazione(&self, k: &str) -> Option<String> {
        self.riga("SELECT v FROM impostazioni WHERE k=?", &[&k]).ok().flatten().and_then(|r| r["v"].as_str().map(String::from))
    }
    pub fn imposta(&self, k: &str, v: &str) -> Result<()> {
        self.fai("INSERT INTO impostazioni VALUES(?,?) ON CONFLICT(k) DO UPDATE SET v=excluded.v", &[&k, &v])?;
        Ok(())
    }
}
