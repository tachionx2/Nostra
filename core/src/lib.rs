//! Il "cervello" di Nostra: lo stesso codice gira nel server PC e nell'app Android.
pub mod automatico;
pub mod cervello;
pub mod coda;
pub mod codice;
pub mod verifica;
pub mod lingua;
pub mod db;
pub mod fonti;
pub mod motori;
pub mod programmi;
pub mod rete;
pub mod segreti;

pub use cervello::{Cervello, Chi, Esito, Opzioni};

pub fn adesso() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Codice casuale esadecimale di `n` byte.
pub fn casuale(n: usize) -> String {
    use rand::RngCore;
    let mut b = vec![0u8; n];
    rand::rng().fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn sha256(b: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}
