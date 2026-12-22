//! Coda della scheda grafica: piu' richieste sullo stesso modello insieme,
//! un solo modello pesante alla volta, precedenza a chi ha priorita' maggiore.
use std::sync::{Arc, Mutex};
use tokio::sync::oneshot;

struct Attesa {
    prio: i32,
    seq: u64,
    chiave: String,
    max: usize,
    tx: oneshot::Sender<Permesso>,
}
#[derive(Default)]
struct Stato {
    attivo: String,
    n: usize,
    seq: u64,
    attesa: Vec<Attesa>,
}
#[derive(Clone, Default)]
pub struct Coda(Arc<Mutex<Stato>>);

pub struct Permesso(Coda);
impl Drop for Permesso {
    fn drop(&mut self) {
        self.0 .0.lock().unwrap().n -= 1;
        self.0.smista();
    }
}

impl Coda {
    /// Mette in coda e restituisce (numero d'ordine, attesa del permesso).
    pub fn prendi(&self, prio: i32, chiave: &str, max: usize) -> (u64, oneshot::Receiver<Permesso>) {
        let (tx, rx) = oneshot::channel();
        let seq = {
            let mut s = self.0.lock().unwrap();
            s.seq += 1;
            let seq = s.seq;
            s.attesa.push(Attesa { prio, seq, chiave: chiave.into(), max, tx });
            seq
        };
        self.smista();
        (seq, rx)
    }

    /// Posizione in coda di `seq` (0 = tocca a lei).
    pub fn posizione(&self, seq: u64) -> usize {
        let s = self.0.lock().unwrap();
        let Some(io) = s.attesa.iter().find(|a| a.seq == seq) else { return 0 };
        s.attesa.iter().filter(|a| !a.tx.is_closed() && (a.prio > io.prio || (a.prio == io.prio && a.seq < seq))).count() + 1
    }

    /// (lavori attivi, lavori in attesa)
    pub fn lunghezza(&self) -> (usize, usize) {
        let s = self.0.lock().unwrap();
        (s.n, s.attesa.iter().filter(|a| !a.tx.is_closed()).count())
    }

    fn smista(&self) {
        loop {
            // Un permesso rifiutato va lasciato cadere fuori dal blocco.
            let rifiutato;
            {
                let mut s = self.0.lock().unwrap();
                s.attesa.retain(|a| !a.tx.is_closed());
                let Some(i) = (0..s.attesa.len()).min_by_key(|&i| (-s.attesa[i].prio, s.attesa[i].seq)) else { return };
                if !(s.n == 0 || (s.attesa[i].chiave == s.attivo && s.n < s.attesa[i].max)) {
                    return;
                }
                let a = s.attesa.remove(i);
                s.attivo = a.chiave;
                s.n += 1;
                rifiutato = a.tx.send(Permesso(self.clone()));
            }
            drop(rifiutato);
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    #[tokio::test]
    async fn ordine_e_condivisione() {
        let c = Coda::default();
        let a = c.prendi(0, "x", 2).1.await.unwrap();
        let b = c.prendi(0, "x", 2).1.await.unwrap();
        let (s1, mut r1) = c.prendi(0, "y", 1);
        let (s2, mut r2) = c.prendi(9, "z", 1);
        assert_eq!((c.posizione(s2), c.posizione(s1)), (1, 2));
        drop(a);
        assert!(r1.try_recv().is_err() && r2.try_recv().is_err());
        drop(b);
        let z = r2.await.unwrap();
        assert!(r1.try_recv().is_err());
        drop(z);
        let y = r1.await.unwrap();
        // chi rinuncia non blocca gli altri
        let (_, r3) = c.prendi(0, "k", 1);
        let (_, r4) = c.prendi(0, "k", 1);
        drop(r3);
        drop(y);
        let k = r4.await.unwrap();
        assert_eq!(c.lunghezza(), (1, 0));
        drop(k);
        assert_eq!(c.lunghezza(), (0, 0));
    }
}
