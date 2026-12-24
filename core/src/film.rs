//! Film brevi: storyboard scritto dal modello, un fotogramma chiave e una clip per ogni inquadratura, montaggio finale.
//! Serve anche a unire video caricati dall'utente. Il montaggio usa FFmpeg, che resta un programma del PC.
use super::*;
use super::opera::{campo, voci, Penna};
use std::path::Path;

impl Cervello {
    fn ffmpeg(&self) -> Option<PathBuf> { programmi::trova("ffmpeg", self.db.impostazione("programma.ffmpeg")) }

    /// Unisce più video in un MP4. `lato` sono larghezza e altezza finali.
    pub(super) async fn monta(&self, video: &[PathBuf], uscita: &Path, lato: (u64, u64), v: &Arc<Vivo>) -> Result<()> {
        let ff = self.ffmpeg().context("per il montaggio serve FFmpeg: installalo dalla pagina Programmi del PC")?;
        ensure!(!video.is_empty(), "nessun video da montare");
        let (w, h) = lato;
        let filtro = |audio: bool| {
            let mut f = String::new();
            for i in 0..video.len() { f += &format!("[{i}:v]scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps=24,format=yuv420p[v{i}];"); }
            for i in 0..video.len() { f += &format!("[v{i}]"); if audio { f += &format!("[{i}:a]"); } }
            f + &format!("concat=n={}:v=1:a={}[v]{}", video.len(), audio as u8, if audio { "[a]" } else { "" })
        };
        // Si prova con l'audio e con il codificatore migliore; se manca qualcosa si ripiega.
        let mut ultimo = String::new();
        for (audio, codec) in [(true, "libx264"), (false, "libx264"), (false, "mpeg4")] {
            let mut c = tokio::process::Command::new(&ff);
            c.arg("-y").arg("-hide_banner").args(["-loglevel", "error"]);
            for p in video { c.arg("-i").arg(p); }
            c.args(["-filter_complex", &filtro(audio), "-map", "[v]"]);
            if audio { c.args(["-map", "[a]", "-c:a", "aac"]); }
            c.args(["-c:v", codec]).args(if codec == "libx264" { vec!["-crf", "18", "-preset", "medium"] } else { vec!["-q:v", "3"] }).args(["-movflags", "+faststart", "-f", "mp4"]).arg(uscita);
            c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).kill_on_drop(true);
            #[cfg(windows)]
            c.creation_flags(0x0800_0000);
            let o = tokio::select! { x = c.output() => x.context("avvio di FFmpeg")?, _ = v.ferma.notified() => bail!("interrotto") };
            if o.status.success() && std::fs::metadata(uscita).map(|m| m.len() > 1000).unwrap_or(false) { return Ok(()) }
            ultimo = String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("").chars().take(200).collect();
        }
        bail!("FFmpeg non è riuscito a montare il video: {ultimo}")
    }

    /// I video allegati, uniti nell'ordine in cui sono stati caricati.
    pub(super) async fn unisci_video(&self, chi: &Chi, conv: &str, ids: &[String], v: &Arc<Vivo>) -> Result<()> {
        let mut p = vec![];
        for f in ids { p.push(self.file_di(chi, f)?.1); }
        v.di(json!({"stato": format!("monto {} video", p.len())}));
        let (id, usc, registra) = self.nuovo_file(chi, "montaggio.mp4", "video/mp4");
        self.monta(&p, &usc, (1280, 720), v).await?;
        registra(self)?;
        self.db.fai("UPDATE messaggi SET file=? WHERE conv=? AND stato='in_corso'", &[&json!([id]).to_string(), &conv])?;
        let t = format!("Ecco il montaggio: {} video uniti in ordine, in formato MP4 1280×720.", p.len());
        *v.testo.lock().unwrap() = t.clone();
        v.di(json!({"file": id, "mime": "video/mp4", "testo": t}));
        Ok(())
    }

    /// Un film breve da una descrizione: storyboard, fotogrammi chiave, clip e montaggio.
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn film(self: &Arc<Self>, chi: &Chi, r: &Value, conv: &str, testo: &str, secondi: u64, m: &Modello, rif: &[String], v: &Arc<Vivo>) -> Result<()> {
        let im = self.scegli("immagine", "", chi).context("per uno storyboard serve anche un modello di immagini: installalo dalla pagina Modelli")?;
        let tm = self.scegli("chat", "", chi).context("per scrivere lo storyboard serve un modello di testo")?;
        let n = (secondi.div_ceil(4)).clamp(2, 12) as usize;
        let durata = (secondi / n as u64).clamp(2, 5);
        let (w, h) = (r["larghezza"].as_u64().unwrap_or(832).clamp(256, 1280) / 32 * 32, r["altezza"].as_u64().unwrap_or(480).clamp(256, 1280) / 32 * 32);

        // 1. Lo storyboard, scritto dal modello di testo.
        v.di(json!({"stato": "scrivo lo storyboard"}));
        let mo = if tm.remoto.is_some() { self.motore_remoto(&tm)? } else {
            let (b, chiave) = tokio::select! { x = self.motori.accendi(&tm) => x?, _ = v.ferma.notified() => { self.motori.spegni().await; bail!("interrotto") } };
            Motore { base: format!("{b}/v1"), chiave, remoto: None }
        };
        let p = Penna { mo, m: &tm, v };
        let sis = "You are a film director planning a short film for an AI image and video generator. Reply ONLY in the requested format. Descriptions must be concrete and visual, in English, with no dialogue and no text on screen.";
        let chiedi = format!("Request:\n{}\n\nPlan exactly {n} shots that tell this as one coherent short film. Format:\nTITLE: <title, in the language of the request>\nCHARACTERS: <every recurring character or object with a fixed, precise look: age, build, hair, clothes, colours; one line>\nSTYLE: <visual style, lighting and palette, one line>\nSHOTS:\n1. <what the first frame of the shot shows: subject, setting, framing> :: <what moves in the shot and how the camera moves>\n2. ...", testo.chars().take(2000).collect::<String>());
        let (mut piano, mut inq) = (String::new(), vec![]);
        for giro in 0..3 {
            piano = self.penna(&p, sis, &chiedi, 1500, if giro == 0 { 0.6 } else { 0.9 }, false).await?.0;
            inq = voci(piano.split_once("SHOTS").map(|x| x.1).unwrap_or(&piano));
            if inq.len() >= 2 { break }
        }
        ensure!(inq.len() >= 2, "il modello non è riuscito a scrivere lo storyboard: riprova o scegli un modello più capace");
        inq.truncate(n);
        let titolo = Some(campo(&piano, "TITLE")).filter(|x| !x.is_empty()).map(|x| x.trim_matches(['"', '«', '»']).to_string()).unwrap_or_else(|| automatico::nome_progetto(testo));
        let (personaggi, stile) = (campo(&piano, "CHARACTERS").to_string(), campo(&piano, "STYLE").to_string());
        let tabella = |fatti: usize| format!("## {titolo}\n\n*Storyboard in {} inquadrature da {durata} secondi.{}*\n\n| N. | Inquadratura | Movimento |\n|---|---|---|\n{}", inq.len(),
            if fatti < inq.len() { format!(" Pronte: {fatti} di {}.", inq.len()) } else { String::new() },
            inq.iter().enumerate().map(|(i, x)| format!("| {} | {} | {} |", i + 1, x.0.replace('|', "/"), x.1.replace('|', "/"))).collect::<Vec<_>>().join("\n"));
        self.mostra(v, &tabella(0));

        // 2. Per ogni inquadratura un fotogramma chiave e la sua clip. I riferimenti tengono uguali i personaggi.
        let mut r2 = r.clone();
        r2["_muto"] = true.into(); r2["larghezza"] = w.into(); r2["altezza"] = h.into(); r2["secondi"] = durata.into();
        let (mut chiavi, mut clip): (Vec<String>, Vec<String>) = (vec![], vec![]);
        for (i, (cosa, moto)) in inq.iter().enumerate() {
            let etichetta = format!("inquadratura {} di {}", i + 1, inq.len());
            v.di(json!({"stato": format!("{etichetta}: fotogramma")}));
            let mut rifs: Vec<String> = if im.riferimenti { rif.iter().take(3).cloned().collect() } else { vec![] };
            // Senza immagini dell'utente, il primo fotogramma fa da riferimento per i successivi.
            if im.riferimenti && rifs.is_empty() { if let Some(k) = chiavi.first() { rifs.push(k.clone()) } }
            let quadro = format!("{cosa}. {personaggi}. {stile}. Cinematic film still, consistent characters{}", if rifs.is_empty() { "" } else { ", same characters and style as the reference image" });
            let k = self.crea(chi, &r2, conv, &quadro, if rifs.is_empty() { "immagine" } else { "modifica" }, &im, &rifs, v).await?;
            v.di(json!({"stato": format!("{etichetta}: clip")}));
            let c = self.crea(chi, &r2, conv, &format!("{moto}. {cosa}. {stile}"), "video", m, std::slice::from_ref(&k), v).await?;
            chiavi.push(k);
            clip.push(c);
            self.mostra(v, &tabella(i + 1));
        }

        // 3. Montaggio.
        let mut percorsi = vec![];
        for c in &clip { percorsi.push(self.file_di(chi, c)?.1); }
        let nome: String = titolo.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(50).collect();
        let (id, usc, registra) = self.nuovo_file(chi, &format!("{}.mp4", if nome.trim().is_empty() { "Film" } else { nome.trim() }), "video/mp4");
        v.di(json!({"stato": "monto il film"}));
        let (file, nota) = match self.monta(&percorsi, &usc, (w, h), v).await {
            Ok(()) => { registra(self)?; ([vec![id], chiavi.clone()].concat(), format!("Sotto trovi il film montato ({} secondi) e i fotogrammi chiave numerati: puoi modificarne uno e rifare la sua clip.", durata as usize * inq.len())) }
            Err(e) if e.to_string() == "interrotto" => return Err(e),
            Err(e) => ([clip.clone(), chiavi.clone()].concat(), format!("Non ho potuto montare il film ({e}): sotto trovi le clip separate e i fotogrammi chiave.")),
        };
        self.db.fai("UPDATE messaggi SET file=? WHERE conv=? AND stato='in_corso'", &[&json!(file).to_string(), &conv])?;
        let t = format!("{}\n\n{nota}", tabella(inq.len()));
        *v.testo.lock().unwrap() = t.clone();
        v.di(json!({"file": file[0], "file_tutti": file, "mime": "video/mp4", "testo": t}));
        Ok(())
    }
}
