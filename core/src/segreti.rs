//! Chiavi e token a riposo. Su Windows sono cifrati per l'utente corrente (DPAPI);
//! altrove il file e' leggibile solo dal proprietario.
use anyhow::Result;
use std::path::Path;

pub fn salva(p: &Path, dati: &[u8]) -> Result<()> {
    let tmp = p.with_extension("tmp");
    let dati = proteggi(dati)?;
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let _ = std::fs::remove_file(&tmp);
        std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?.write_all(&dati)?;
    }
    #[cfg(not(unix))]
    std::fs::write(&tmp, &dati)?;
    std::fs::rename(tmp, p)?;
    Ok(())
}

pub fn leggi(p: &Path) -> Result<Vec<u8>> {
    sproteggi(&std::fs::read(p)?)
}

#[cfg(not(windows))]
fn proteggi(d: &[u8]) -> Result<Vec<u8>> {
    Ok(d.to_vec())
}
#[cfg(not(windows))]
fn sproteggi(d: &[u8]) -> Result<Vec<u8>> {
    Ok(d.to_vec())
}

#[cfg(windows)]
fn dpapi(d: &[u8], cifra: bool) -> Result<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::*;
    let ing = CRYPT_INTEGER_BLOB { cbData: d.len() as u32, pbData: d.as_ptr() as *mut u8 };
    let mut usc = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    let ok = unsafe {
        if cifra {
            CryptProtectData(&ing, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut usc)
        } else {
            CryptUnprotectData(&ing, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut usc)
        }
    };
    anyhow::ensure!(ok != 0, "protezione di Windows non riuscita");
    let v = unsafe { std::slice::from_raw_parts(usc.pbData, usc.cbData as usize).to_vec() };
    unsafe { LocalFree(usc.pbData as _) };
    Ok(v)
}
#[cfg(windows)]
fn proteggi(d: &[u8]) -> Result<Vec<u8>> {
    dpapi(d, true)
}
#[cfg(windows)]
fn sproteggi(d: &[u8]) -> Result<Vec<u8>> {
    dpapi(d, false)
}
