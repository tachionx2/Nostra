//! Officina: esegue sul PC i progetti che usano programmi esterni (Blender, Godot, FreeCAD, compilatori…).
//! Il codice qui NON è isolato dal PC: per questo è spento finché il proprietario non lo attiva, e solo lui può usarlo.
use crate::codice::percorso_valido;
use anyhow::{anyhow, bail, ensure, Context, Result};
use include_dir::{include_dir, Dir};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::{Duration, SystemTime},
};
use tokio::{io::AsyncReadExt, process::Command, sync::Notify};

static MODELLI: Dir = include_dir!("$CARGO_MANIFEST_DIR/modelli");

/// Tipi di progetto con un modello di partenza e un comando sul PC.
pub const TIPI: &[&str] = &["python", "cpp", "csharp", "electron", "estensione", "godot", "script", "blender", "freecad", "ottica", "unity", "unreal"];

pub fn guida(tipo: &str) -> &'static str {
    match tipo {
        "python" => "\nPython 3.13 per PC con interfaccia grafica. Il file di avvio è main.py; per la finestra usa tkinter/ttk (già compreso) oppure PySide6 se serve qualcosa di ricco, e scrivi le librerie in requirements.txt, una per riga. Mantieni l'argomento --prova, che apre la finestra e la chiude da sola. I lavori lunghi vanno in un thread, mai nel ciclo della finestra. Salva i file prodotti nella cartella indicata da os.environ.get('NOSTRA_USCITA','uscita').",
        "cpp" => "\nC++20 con CMake. I sorgenti stanno in src/ e CMakeLists.txt li trova da solo: non cambiarlo se non servono librerie. Codice portabile tra MSVC e GCC, niente avvisi. Per una finestra su Windows usa le API Win32 (aggiungi WIN32 ad add_executable e le librerie necessarie).",
        "csharp" => "\nApplicazione Windows in C# con WinForms, .NET 10. Il progetto è App.csproj, l'avvio è Program.cs. Costruisci l'interfaccia dal codice, senza file .Designer. Usa async/await per i lavori lunghi.",
        "electron" => "\nApp desktop Electron. main.js è il processo principale, index.html la pagina. Mantieni contextIsolation e sandbox attivi e nodeIntegration spento; se la pagina ha bisogno di file o sistema usa preload.js con contextBridge e ipcMain.handle, controllando gli argomenti. Mantieni la gestione di --prova.",
        "estensione" => "\nEstensione Manifest V3 per Chrome, Edge e Firefox con lo stesso codice (const api = globalThis.browser ?? chrome). Chiedi solo i permessi indispensabili. Niente codice da internet, niente eval, niente script dentro l'HTML. Se serve un processo di fondo scrivi nel manifest sia background.service_worker sia background.scripts con lo stesso file.",
        "godot" => "\nGioco Godot 4 in GDScript con tipi espliciti. La scena principale è main.tscn; quando puoi crea i nodi dal codice, così le scene restano semplici e valide. Nei file .tscn ogni ext_resource ha un id e un percorso res:// esistente. Comandi a tocco E da tastiera. Disegna la grafica dal codice se non ci sono immagini. Non cambiare export_presets.cfg e costruisci.sh.",
        "script" => "\nScript per PowerShell (main.ps1) e shell Linux (main.sh): aggiorna quello richiesto, o entrambi. In PowerShell usa $ErrorActionPreference='Stop' e param(); in bash usa set -euo pipefail e le virgolette. Prima di cancellare o modificare in massa prevedi una modalità di prova e chiedi conferma. Non toccare impostazioni di sicurezza.",
        "blender" => "\nScript Python per Blender (4.2 o successivo), eseguito senza finestra: main.py. Parti da bpy.ops.wm.read_factory_settings(use_empty=True), crea la geometria con bpy o bmesh, i materiali con nodi (cerca il nodo per tipo BSDF_PRINCIPLED, non per nome) e salva in NOSTRA_USCITA modello.blend, modello.glb (bpy.ops.export_scene.gltf) e, se utile per la stampa 3D, modello.stl (bpy.ops.wm.stl_export). Rendi l'anteprima con Cycles, pochi campioni. Per scheletri, animazioni e mondi usa le ricette già provate del file nostra_blender.py del progetto (import nostra_blender as nb; non riscriverlo): nb.scheletro(oggetto, ossa=5) per code, tentacoli e bracci; nb.scheletro_umanoide(oggetto) per figure in piedi con le braccia aperte; nb.ondeggia(armatura) e nb.cammina(armatura) per animare; nb.terreno(lato, celle, altezza, seme), nb.albero(), nb.sparpaglia(terreno, modello, quanti) per i mondi procedurali; nb.sole(), nb.giro_camera(centro, raggio, altezza, fotogrammi), nb.materiale(oggetto, colore, metallo, ruvido) e nb.salva(\"modello\") che scrive .blend e .glb con scheletri e animazioni. Per rifinire una mesh importata (per esempio un GLB creato da un'immagine) usa bpy.ops.import_scene.gltf e poi le stesse ricette.",
        "freecad" => "\nScript Python per FreeCAD, eseguito senza finestra: main.py. Usa il modulo Part (makeBox, makeCylinder, cut, fuse, makeFillet, extrude, revolve) con le misure in millimetri come costanti in alto. Salva in NOSTRA_USCITA pezzo.FCStd, pezzo.step (exportStep) e pezzo.stl (MeshPart). Non importare FreeCADGui. Stampa volume e isValid().",
        "ottica" => "\nProgettazione ottica con ray tracing sequenziale in Python con Optiland 0.7 (main.py). Lunghezze in mm, onde in micrometri. Uso: lente = Optic(); lente.surfaces.add(index, radius=, thickness=, material='N-BK7', conic=, is_stop=True); specchio con material='mirror'; asferica con surface_type='even_asphere', coefficients=[...]; lente.set_aperture('EPD', d); lente.fields.set_type('angle'); lente.fields.add(y=); lente.wavelengths.add(0.5876, is_primary=True); lente.updater.image_solve(). Analisi in optiland.analysis: SpotDiagram, RayFan, Distortion, FieldCurvature; optiland.mtf.GeometricMTF, FFTMTF; optiland.optimization: OptimizationProblem, OptimizerGeneric. Salva in NOSTRA_USCITA i grafici PNG, lente.len con save_oslo_file (OSLO EDU accetta fino a 10 superfici) e lente.zmx con save_zemax_file. Confronta sempre la focale parassiale con un calcolo analitico.",
        "unity" => "\nProgetto Unity 6 in C#. Il codice di gioco sta in Assets/Scripts; costruisci oggetti e interfaccia dal codice, perché le scene .unity non si scrivono a mano. Non cambiare Assets/Editor/Costruttore.cs, che crea l'exe e l'APK. Usa Input con supporto sia a tocco sia a tastiera.",
        "unreal" => "\nProgetto Unreal Engine 5. main.py è uno script eseguito dentro l'editor (modulo unreal): crea livelli, attori e materiali con i sottosistemi LevelEditorSubsystem ed EditorActorSubsystem. Usa le forme di /Engine/BasicShapes. Il gioco in C++ va in Source/ con i file .Build.cs e .Target.cs. Non inventare funzioni: se non sei certo che esista, dillo.",
        _ => "",
    }
}

/// File iniziali di un progetto.
pub fn scheletro(tipo: &str, nome: &str, id: &str) -> Vec<(String, String)> {
    let pulito: String = nome.chars().filter(|c| c.is_alphanumeric() || " -".contains(*c)).take(40).collect();
    let pulito = if pulito.trim().is_empty() { "Programma".to_string() } else { pulito.trim().to_string() };
    let mut file: String = pulito.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if file.is_empty() || !file.starts_with(|c: char| c.is_ascii_alphabetic()) { file = format!("App{file}"); }
    let file: String = file.chars().take(20).collect();
    let sost = |t: &str| t.replace("@NOME@", &pulito).replace("@FILE@", &file).replace("@UE@", &file).replace("@PAC@", &format!("nostra.app.p{id}")).replace("@ID@", &format!("p{id}"));
    let mut out = vec![];
    fn giro(d: &Dir, base: &str, f: &mut dyn FnMut(String, &str)) {
        for x in d.files() {
            if let (Some(p), Some(t)) = (x.path().to_str(), x.contents_utf8()) { f(p.replace('\\', "/").trim_start_matches(base).to_string(), t) }
        }
        for x in d.dirs() { giro(x, base, f) }
    }
    if let Some(d) = MODELLI.get_dir(tipo) { giro(d, &format!("{tipo}/"), &mut |p, t| out.push((sost(&p), sost(t)))); }
    if !out.is_empty() { out.push((".gitignore".into(), "uscita/\nbuild/\nbin/\nobj/\nnode_modules/\n.godot/\n.ambiente/\n__pycache__/\nLibrary/\nTemp/\nLogs/\nIntermediate/\nDerivedDataCache/\nSaved/\nBinaries/\n".into())); }
    out.sort();
    out
}

// ---------- programmi installati ----------
pub struct Programma {
    pub id: &'static str,
    pub nome: &'static str,
    pub serve_a: &'static str,
    /// Identificativo per l'installazione con winget; vuoto se va scaricato dal sito.
    pub winget: &'static str,
    pub sito: &'static str,
    comandi: &'static [&'static str],
    /// Percorsi sotto Programmi; * vale per una cartella qualsiasi.
    windows: &'static [&'static str],
}
pub const PROGRAMMI: &[Programma] = &[
    Programma { id: "python", nome: "Python", serve_a: "Programmi con finestre, calcoli, ottica", winget: "Python.Python.3.13", sito: "https://www.python.org/downloads/", comandi: &["python3", "python"], windows: &["%LOCALAPPDATA%/Programs/Python/Python3*/python.exe", "%ProgramFiles%/Python3*/python.exe"] },
    Programma { id: "cmake", nome: "CMake", serve_a: "C++", winget: "Kitware.CMake", sito: "https://cmake.org/download/", comandi: &["cmake"], windows: &["%ProgramFiles%/CMake/bin/cmake.exe"] },
    Programma { id: "cpp", nome: "Compilatore C++ (MinGW)", serve_a: "C++", winget: "BrechtSanders.WinLibs.POSIX.UCRT", sito: "https://winlibs.com", comandi: &["g++", "clang++"], windows: &["%LOCALAPPDATA%/Microsoft/WinGet/Packages/BrechtSanders.WinLibs*/mingw64/bin/g++.exe"] },
    Programma { id: "dotnet", nome: ".NET SDK 10", serve_a: "Programmi Windows in C#", winget: "Microsoft.DotNet.SDK.10", sito: "https://dotnet.microsoft.com/download", comandi: &["dotnet"], windows: &["%ProgramFiles%/dotnet/dotnet.exe"] },
    Programma { id: "node", nome: "Node.js", serve_a: "Electron", winget: "OpenJS.NodeJS.LTS", sito: "https://nodejs.org", comandi: &["node"], windows: &["%ProgramFiles%/nodejs/node.exe"] },
    Programma { id: "powershell", nome: "PowerShell", serve_a: "Script per Windows", winget: "Microsoft.PowerShell", sito: "https://github.com/PowerShell/PowerShell", comandi: &["pwsh", "powershell"], windows: &["%ProgramFiles%/PowerShell/7/pwsh.exe", "%SystemRoot%/System32/WindowsPowerShell/v1.0/powershell.exe"] },
    Programma { id: "bash", nome: "Git con Bash", serve_a: "Script per Linux", winget: "Git.Git", sito: "https://git-scm.com/download/win", comandi: &["bash"], windows: &["%ProgramFiles%/Git/bin/bash.exe"] },
    Programma { id: "ffmpeg", nome: "FFmpeg", serve_a: "Montaggio dei video e degli storyboard", winget: "Gyan.FFmpeg", sito: "https://ffmpeg.org/download.html", comandi: &["ffmpeg"], windows: &["%LOCALAPPDATA%/Microsoft/WinGet/Packages/Gyan.FFmpeg*/ffmpeg-*/bin/ffmpeg.exe", "%LOCALAPPDATA%/Microsoft/WinGet/Links/ffmpeg.exe", "%ProgramFiles%/ffmpeg/bin/ffmpeg.exe"] },
    Programma { id: "blender", nome: "Blender", serve_a: "Modelli 3D e mesh", winget: "BlenderFoundation.Blender", sito: "https://www.blender.org/download/", comandi: &["blender"], windows: &["%ProgramFiles%/Blender Foundation/Blender */blender.exe"] },
    Programma { id: "freecad", nome: "FreeCAD", serve_a: "CAD parametrico", winget: "FreeCAD.FreeCAD", sito: "https://www.freecad.org/downloads.php", comandi: &["freecadcmd", "FreeCADCmd", "freecad.cmd"], windows: &["%ProgramFiles%/FreeCAD*/bin/FreeCADCmd.exe", "%ProgramFiles%/FreeCAD*/bin/freecadcmd.exe", "%LOCALAPPDATA%/Programs/FreeCAD*/bin/freecadcmd.exe"] },
    Programma { id: "godot", nome: "Godot", serve_a: "Giochi", winget: "GodotEngine.GodotEngine", sito: "https://godotengine.org/download", comandi: &["godot", "godot4"], windows: &["%LOCALAPPDATA%/Microsoft/WinGet/Packages/GodotEngine.GodotEngine_*/Godot_v4*win64.exe", "%ProgramFiles%/Godot/Godot*.exe"] },
    Programma { id: "unity", nome: "Unity", serve_a: "Giochi; richiede un account Unity e la sua licenza", winget: "Unity.UnityHub", sito: "https://unity.com/download", comandi: &["unity-editor"], windows: &["%ProgramFiles%/Unity/Hub/Editor/*/Editor/Unity.exe"] },
    Programma { id: "unreal", nome: "Unreal Engine 5", serve_a: "Giochi; richiede un account Epic e molto spazio", winget: "", sito: "https://www.unrealengine.com/download", comandi: &["UnrealEditor-Cmd"], windows: &["%ProgramFiles%/Epic Games/UE_5*/Engine/Binaries/Win64/UnrealEditor-Cmd.exe"] },
    Programma { id: "oslo", nome: "OSLO EDU", serve_a: "Apre i file lente.len; fino a 10 superfici", winget: "", sito: "https://lambdares.com/oslo-edu-download", comandi: &[], windows: &["%ProgramFiles%/OSLO*/*/oslo*.exe", "%ProgramFiles(x86)%/OSLO*/*/oslo*.exe", "%ProgramFiles(x86)%/OSLO*/oslo*.exe", "%ProgramFiles%/OSLO*/oslo*.exe", "%SystemDrive%/OSLO*/oslo*.exe", "%PUBLIC%/OSLO*/oslo*.exe"] },
];

/// Confronto con un solo tipo di jolly (*), senza distinguere maiuscole.
fn somiglia(modello: &str, t: &str) -> bool {
    let (m, t) = (modello.to_lowercase(), t.to_lowercase());
    let p: Vec<&str> = m.split('*').collect();
    if p.len() == 1 { return m == t }
    if !t.starts_with(p[0]) { return false }
    let mut i = p[0].len();
    for x in &p[1..p.len() - 1] {
        match t[i..].find(x) { Some(k) => i += k + x.len(), None => return false }
    }
    let u = p[p.len() - 1];
    t.len() >= i + u.len() && t.ends_with(u)
}
fn espandi(m: &str) -> Vec<PathBuf> {
    let mut testo = m.to_string();
    while let Some(a) = testo.find('%') {
        let Some(b) = testo[a + 1..].find('%') else { return vec![] };
        let Ok(v) = std::env::var(&testo[a + 1..a + 1 + b]) else { return vec![] };
        testo = format!("{}{}{}", &testo[..a], v.replace('\\', "/"), &testo[a + b + 2..]);
    }
    let mut parti = testo.split('/');
    let mut v = vec![PathBuf::from(format!("{}/", parti.next().unwrap_or("")))];
    for x in parti.filter(|x| !x.is_empty()) {
        v = v.into_iter().flat_map(|d| -> Vec<PathBuf> {
            if !x.contains('*') { let p = d.join(x); return if p.exists() { vec![p] } else { vec![] } }
            let mut y: Vec<PathBuf> = std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.file_name().to_str().is_some_and(|n| somiglia(x, n))).map(|e| e.path()).collect();
            y.sort_by_key(|p| versione(&p.file_name().unwrap_or_default().to_string_lossy()));
            y.reverse(); // la versione più recente per prima
            y
        }).collect();
    }
    v
}
/// "Blender 4.10" viene dopo "Blender 4.9".
fn versione(n: &str) -> Vec<u64> {
    n.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse().ok()).collect()
}
pub fn nel_path(nome: &str) -> Option<PathBuf> {
    let est: &[&str] = if cfg!(windows) { &[".exe", ".cmd"] } else { &[""] };
    std::env::split_paths(&std::env::var_os("PATH")?).flat_map(|d| est.iter().map(move |e| d.join(format!("{nome}{e}"))))
        // Le finte scorciatoie di Windows per il Microsoft Store non sono il programma.
        .find(|p| p.is_file() && !p.to_string_lossy().contains("WindowsApps"))
}
/// Dove si trova un programma: scelta manuale, cartelle note, PATH.
pub fn trova(id: &str, manuale: Option<String>) -> Option<PathBuf> {
    if let Some(p) = manuale.filter(|p| !p.is_empty()).map(PathBuf::from).filter(|p| p.is_file()) { return Some(p) }
    let g = PROGRAMMI.iter().find(|p| p.id == id)?;
    if cfg!(windows) {
        if let Some(p) = g.windows.iter().flat_map(|m| espandi(m)).find(|p| p.is_file() && !p.to_string_lossy().to_lowercase().contains("console")) { return Some(p) }
    }
    if id == "cpp" && cfg!(windows) && !visual_studio().is_empty() { return visual_studio().into_iter().next() }
    g.comandi.iter().find_map(|c| nel_path(c))
}
fn visual_studio() -> Vec<PathBuf> {
    ["%ProgramFiles%/Microsoft Visual Studio/*/*/VC/Tools/MSVC/*/bin/Hostx64/x64/cl.exe", "%ProgramFiles(x86)%/Microsoft Visual Studio/*/*/VC/Tools/MSVC/*/bin/Hostx64/x64/cl.exe"].iter().flat_map(|m| espandi(m)).collect()
}

// ---------- azioni ----------
/// Azioni possibili per un tipo di progetto: (id, etichetta, programma).
pub fn azioni(tipo: &str) -> &'static [(&'static str, &'static str, &'static str)] {
    match tipo {
        "python" => &[("esegui", "Avvia sul PC", "python"), ("costruisci", "Crea il programma", "python")],
        "cpp" => &[("esegui", "Compila e avvia", "cmake"), ("costruisci", "Crea il programma", "cmake")],
        "csharp" => &[("esegui", "Compila e avvia", "dotnet"), ("costruisci", "Crea l'exe", "dotnet")],
        "electron" => &[("esegui", "Avvia sul PC", "node"), ("costruisci", "Crea l'exe", "node")],
        "godot" => &[("esegui", "Gioca sul PC", "godot"), ("controlla", "Controlla il gioco", "godot"), ("apri", "Apri in Godot", "godot")],
        "script" => &[("esegui", "Esegui PowerShell", "powershell"), ("esegui_sh", "Esegui bash", "bash")],
        "blender" => &[("esegui", "Crea con Blender", "blender"), ("apri", "Apri in Blender", "blender")],
        "freecad" => &[("esegui", "Crea con FreeCAD", "freecad"), ("apri", "Apri in FreeCAD", "freecad")],
        "ottica" => &[("esegui", "Traccia i raggi", "python"), ("apri", "Apri in OSLO", "oslo")],
        "unity" => &[("costruisci", "Crea l'exe", "unity"), ("costruisci_apk", "Crea l'APK", "unity"), ("apri", "Apri in Unity", "unity")],
        "unreal" => &[("esegui", "Crea il livello", "unreal"), ("costruisci", "Crea il gioco", "unreal"), ("apri", "Apri in Unreal", "unreal")],
        "scienza" | "codice" => &[("esegui", "Esegui Python sul PC", "python")],
        _ => &[],
    }
}

pub struct Passo {
    pub prog: PathBuf,
    pub arg: Vec<String>,
    /// Il programma resta aperto da solo: non si aspetta che finisca.
    pub libero: bool,
}
fn passo(prog: impl Into<PathBuf>, arg: &[&str]) -> Passo {
    Passo { prog: prog.into(), arg: arg.iter().map(|x| x.to_string()).collect(), libero: false }
}
fn primo(d: &Path, est: &str) -> Option<String> {
    let mut v: Vec<String> = std::fs::read_dir(d).ok()?.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| n.to_lowercase().ends_with(est)).collect();
    v.sort();
    v.into_iter().next()
}

/// I comandi da eseguire, uno dopo l'altro. `dir` contiene già i file del progetto.
pub fn piano(tipo: &str, azione: &str, dir: &Path, cerca: &dyn Fn(&str) -> Option<PathBuf>) -> Result<Vec<Passo>> {
    let (_, _, pid) = azioni(tipo).iter().find(|a| a.0 == azione).ok_or_else(|| anyhow!("azione non disponibile per questo progetto"))?;
    let trova = |id: &str| cerca(id).ok_or_else(|| anyhow!("{} non è installato: aprilo da Impostazioni → Programmi", PROGRAMMI.iter().find(|p| p.id == id).map(|p| p.nome).unwrap_or(id)));
    let p = trova(pid)?;
    let u = dir.join("uscita");
    let us = u.to_string_lossy().into_owned();
    let d = dir.to_string_lossy().into_owned();
    let nome_exe = std::env::consts::EXE_SUFFIX;
    let libero = |prog: PathBuf, arg: &[&str]| Passo { libero: true, ..passo(prog, arg) };
    Ok(match (tipo, azione) {
        ("python" | "ottica" | "scienza" | "codice", "esegui" | "costruisci") => {
            ensure!(dir.join("main.py").exists(), "manca il file main.py");
            // Ambiente separato per ogni progetto: le librerie non toccano il Python del PC.
            let amb = dir.join(".ambiente");
            let py = if cfg!(windows) { amb.join("Scripts/python.exe") } else { amb.join("bin/python") };
            let mut v = vec![];
            if !py.exists() { v.push(passo(p, &["-m", "venv", &amb.to_string_lossy()])); }
            let req = std::fs::read_to_string(dir.join("requirements.txt")).unwrap_or_default();
            let serve = req.lines().any(|l| !l.trim().is_empty() && !l.trim().starts_with('#'));
            if serve { v.push(passo(&py, &["-m", "pip", "install", "--disable-pip-version-check", "-q", "-r", "requirements.txt"])); }
            if azione == "costruisci" {
                v.push(passo(&py, &["-m", "pip", "install", "--disable-pip-version-check", "-q", "pyinstaller"]));
                v.push(passo(&py, &["-m", "PyInstaller", "--noconfirm", "--onefile", "--windowed", "--name", "Programma", "--distpath", &us, "--workpath", "build", "--specpath", "build", "main.py"]));
            } else { v.push(passo(&py, &["-u", "main.py"])); }
            v
        }
        ("cpp", _) => {
            let b = dir.join("build");
            let bs = b.to_string_lossy().into_owned();
            let mut conf = vec!["-S".to_string(), d.clone(), "-B".into(), bs.clone(), "-DCMAKE_BUILD_TYPE=Release".into(), format!("-DCMAKE_RUNTIME_OUTPUT_DIRECTORY={us}"), format!("-DCMAKE_RUNTIME_OUTPUT_DIRECTORY_RELEASE={us}")];
            if cfg!(windows) && visual_studio().is_empty() {
                let g = trova("cpp")?;
                let bin = g.parent().unwrap_or(dir).to_path_buf();
                conf.extend(["-G".into(), "MinGW Makefiles".into(), format!("-DCMAKE_CXX_COMPILER={}", g.display()), format!("-DCMAKE_MAKE_PROGRAM={}", bin.join("mingw32-make.exe").display())]);
            }
            let mut v = vec![Passo { prog: p.clone(), arg: conf, libero: false }, passo(p, &["--build", &bs, "--config", "Release", "--parallel"])];
            if azione == "esegui" { v.push(passo("@uscita", &[])); }
            v
        }
        ("csharp", "costruisci") => vec![passo(p, &["publish", "-c", "Release", "-r", "win-x64", "--self-contained", "true", "-p:PublishSingleFile=true", "-p:IncludeNativeLibrariesForSelfExtract=true", "-p:DebugType=none", "-o", &us])],
        ("csharp", _) => vec![passo(p, &["run", "-c", "Release"])],
        ("electron", _) => {
            // npm si avvia attraverso node: niente interpreti di comandi di mezzo.
            let npm = p.parent().map(|x| x.join("node_modules/npm/bin/npm-cli.js")).filter(|x| x.exists()).or_else(|| p.parent().and_then(|x| x.parent()).map(|x| x.join("lib/node_modules/npm/bin/npm-cli.js")).filter(|x| x.exists())).context("npm non trovato: reinstalla Node.js")?;
            let n = npm.to_string_lossy().into_owned();
            vec![passo(&p, &[&n, "install", "--no-audit", "--no-fund"]), passo(&p, &[&n, "run", if azione == "esegui" { "start" } else { "exe" }])]
        }
        ("godot", "apri") => vec![libero(p, &["--path", &d, "-e"])],
        ("godot", "controlla") => vec![passo(&p, &["--headless", "--path", &d, "--import"]), passo(&p, &["--headless", "--path", &d, "--quit-after", "120"])],
        ("godot", _) => vec![passo(&p, &["--headless", "--path", &d, "--import"]), passo(&p, &["--path", &d])],
        ("script", "esegui") => vec![passo(p, &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", &primo(dir, ".ps1").context("manca lo script main.ps1")?])],
        ("script", _) => vec![passo(p, &[&primo(dir, ".sh").context("manca lo script main.sh")?])],
        ("blender", "apri") => vec![libero(p, &[&u.join("modello.blend").to_string_lossy()])],
        ("blender", _) => vec![passo(p, &["--background", "--factory-startup", "--python-exit-code", "1", "--python-expr", &format!("import sys; sys.path.insert(0, r'{}')", dir.display()), "--python", &dir.join("main.py").to_string_lossy()])],
        ("freecad", "apri") => {
            let vista = ["FreeCAD", "freecad"].iter().map(|n| p.with_file_name(format!("{n}{nome_exe}"))).find(|x| x.is_file()).unwrap_or(p);
            vec![libero(vista, &[&u.join("pezzo.FCStd").to_string_lossy()])]
        }
        ("freecad", _) => vec![passo(p, &["main.py"])],
        ("ottica", "apri") => {
            ensure!(u.join("lente.len").exists(), "prima traccia i raggi: così si crea lente.len");
            vec![libero(p, &[&u.join("lente.len").to_string_lossy()])]
        }
        ("unity", "apri") => vec![libero(p, &["-projectPath", &d])],
        ("unity", a) => {
            let mut v = vec!["-batchmode", "-quit", "-projectPath", &d, "-logFile", "-", "-executeMethod", if a == "costruisci" { "Costruttore.Windows" } else { "Costruttore.Android" }];
            if a != "costruisci" { v.extend(["-buildTarget", "Android"]); }
            vec![passo(p, &v)]
        }
        ("unreal", a) => {
            let prog = dir.join(primo(dir, ".uproject").context("manca il file .uproject")?).to_string_lossy().into_owned();
            match a {
                "apri" => vec![libero(p.with_file_name(format!("UnrealEditor{nome_exe}")), &[&prog])],
                "costruisci" => {
                    let motore = p.ancestors().nth(3).context("cartella di Unreal non riconosciuta")?;
                    let uat = motore.join(if cfg!(windows) { "Build/BatchFiles/RunUAT.bat" } else { "Build/BatchFiles/RunUAT.sh" });
                    vec![passo(uat, &["BuildCookRun", &format!("-project={prog}"), "-noP4", "-platform=Win64", "-clientconfig=Shipping", "-cook", "-build", "-stage", "-pak", "-archive", &format!("-archivedirectory={us}"), "-unattended"])]
                }
                _ => vec![passo(p, &[&prog, &format!("-ExecutePythonScript={}", dir.join("main.py").display()), "-unattended", "-nosplash", "-nullrhi", "-stdout"])],
            }
        }
        _ => bail!("azione non disponibile"),
    })
}

/// Scrive i file del progetto nella sua cartella; toglie quelli che non esistono più, non i risultati.
pub fn prepara(dir: &Path, file: &[(String, String)]) -> Result<()> {
    for (p, _) in file { ensure!(percorso_valido(p), "percorso non valido: {p}"); }
    std::fs::create_dir_all(dir.join("uscita"))?;
    let elenco = dir.join(".elenco-nostra");
    for v in std::fs::read_to_string(&elenco).unwrap_or_default().lines() {
        if percorso_valido(v) && !file.iter().any(|f| f.0 == v) { let _ = std::fs::remove_file(dir.join(v)); }
    }
    for (p, t) in file {
        let q = dir.join(p);
        std::fs::create_dir_all(q.parent().unwrap())?;
        // PowerShell 5 legge gli accenti solo se il file dichiara la codifica.
        let t = if p.to_lowercase().ends_with(".ps1") && !t.starts_with('\u{feff}') { format!("\u{feff}{t}") } else { t.clone() };
        if std::fs::read_to_string(&q).ok().as_deref() != Some(&t) { std::fs::write(q, t)?; }
    }
    std::fs::write(elenco, file.iter().map(|f| f.0.as_str()).collect::<Vec<_>>().join("\n"))?;
    Ok(())
}

/// Esegue i passi; `di` riceve l'uscita man mano. Alla fine o allo stop non resta nulla in esecuzione.
pub async fn esegui(passi: Vec<Passo>, dir: &Path, ferma: Arc<Notify>, max: Duration, di: impl Fn(String)) -> Result<()> {
    let fine = tokio::time::Instant::now() + max;
    for p in passi {
        let prog = if p.prog == Path::new("@uscita") { eseguibile_in(&dir.join("uscita")).context("la compilazione non ha prodotto un programma")? } else { p.prog.clone() };
        di(format!("› {} {}\n", prog.file_name().unwrap_or_default().to_string_lossy(), p.arg.join(" ").replace(&*dir.to_string_lossy(), ".")));
        let mut c = Command::new(&prog);
        c.args(&p.arg).current_dir(dir).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true)
            .env("PWD", dir).env("NOSTRA_USCITA", dir.join("uscita")).env("PYTHONIOENCODING", "utf-8").env("PYTHONUTF8", "1").env("PYTHONUNBUFFERED", "1").env("DOTNET_CLI_TELEMETRY_OPTOUT", "1").env("DOTNET_NOLOGO", "1");
        for k in ["NOSTRA_DIR", "NOSTRA_MOTORE", "NOSTRA_PORTA", "GH_TOKEN", "GITHUB_TOKEN"] { c.env_remove(k); }
        if let Some(b) = prog.parent().filter(|b| b.is_absolute()) {
            // I compilatori hanno bisogno delle librerie che stanno accanto a loro.
            let mut v = vec![b.to_path_buf()];
            if let Some(x) = std::env::var_os("PATH") { v.extend(std::env::split_paths(&x)); }
            if let Ok(x) = std::env::join_paths(v) { c.env("PATH", x); }
        }
        #[cfg(windows)]
        c.creation_flags(0x0800_0000);
        #[cfg(unix)]
        c.process_group(0);
        if p.libero {
            c.stdout(Stdio::null()).stderr(Stdio::null()).kill_on_drop(false).spawn().with_context(|| format!("non riesco ad aprire {}", prog.display()))?;
            di("Aperto sul PC.\n".into());
            continue;
        }
        let mut f = c.spawn().with_context(|| format!("non riesco ad avviare {}", prog.display()))?;
        let id = f.id();
        let (tx, mut rx) = tokio::sync::mpsc::channel::<Vec<u8>>(64);
        fn leggi(mut r: impl tokio::io::AsyncRead + Unpin + Send + 'static, tx: tokio::sync::mpsc::Sender<Vec<u8>>) {
            tokio::spawn(async move {
                let mut b = vec![0u8; 8192];
                while let Ok(n) = r.read(&mut b).await { if n == 0 || tx.send(b[..n].to_vec()).await.is_err() { break } }
            });
        }
        leggi(f.stdout.take().unwrap(), tx.clone());
        leggi(f.stderr.take().unwrap(), tx);
        let mut coda: Vec<u8> = vec![];
        let mut scritti = 0usize;
        let mut manda = |b: Vec<u8>, coda: &mut Vec<u8>| {
            coda.extend(b);
            // si manda solo fino all'ultimo carattere completo
            let n = match std::str::from_utf8(coda) { Ok(_) => coda.len(), Err(e) if e.error_len().is_none() => e.valid_up_to(), Err(_) => coda.len() };
            let t = String::from_utf8_lossy(&coda[..n]).into_owned();
            coda.drain(..n);
            scritti += t.len();
            if scritti < 400_000 && !t.is_empty() { di(t) }
        };
        let esito = loop {
            tokio::select! {
                Some(b) = rx.recv() => manda(b, &mut coda),
                s = f.wait() => break Ok(s?),
                _ = ferma.notified() => break Err(anyhow!("interrotto")),
                _ = tokio::time::sleep_until(fine) => break Err(anyhow!("fermato: ha superato {} minuti", max.as_secs() / 60)),
            }
        };
        // Anche i programmi avviati dal programma vanno chiusi.
        termina(id).await;
        let s = match esito { Ok(s) => s, Err(e) => { let _ = f.kill().await; return Err(e) } };
        while let Ok(Some(b)) = tokio::time::timeout(Duration::from_millis(500), rx.recv()).await { manda(b, &mut coda) }
        ensure!(s.success(), "{} è terminato con errore ({})", prog.file_name().unwrap_or_default().to_string_lossy(), s.code().map(|c| c.to_string()).unwrap_or("interrotto".into()));
    }
    Ok(())
}
async fn termina(id: Option<u32>) {
    let Some(id) = id else { return };
    #[cfg(windows)]
    let _ = { let mut c = Command::new("taskkill"); c.args(["/T", "/F", "/PID", &id.to_string()]).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(0x0800_0000); c.status().await };
    #[cfg(unix)]
    let _ = Command::new("kill").args(["-KILL", "--", &format!("-{id}")]).stdout(Stdio::null()).stderr(Stdio::null()).status().await;
}
fn eseguibile_in(d: &Path) -> Option<PathBuf> {
    std::fs::read_dir(d).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_file() && if cfg!(windows) { p.extension().is_some_and(|e| e == "exe") } else { p.extension().is_none() }).max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
}

/// File creati o cambiati dopo `da` nella cartella uscita. Le cartelle (per esempio un gioco Unity) diventano un solo .zip.
pub fn risultati(dir: &Path, da: SystemTime) -> Vec<(String, PathBuf, u64)> {
    let da = da - Duration::from_secs(2);
    fn tutti(d: &Path, v: &mut Vec<PathBuf>, liv: usize) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() && liv < 20 { tutti(&e.path(), v, liv + 1) } else if t.is_file() { v.push(e.path()) }
        }
    }
    let nuovo = |p: &Path| p.metadata().and_then(|m| m.modified()).map(|t| t >= da).unwrap_or(false);
    let mut v = vec![];
    let u = dir.join("uscita");
    for e in std::fs::read_dir(&u).into_iter().flatten().flatten() {
        let (p, nome) = (e.path(), e.file_name().to_string_lossy().into_owned());
        // cartelle e file di servizio di Electron e Python
        if nome.starts_with('.') || nome == "win-unpacked" || nome == "__pycache__" || nome.starts_with("builder-") { continue }
        if p.is_file() {
            if nuovo(&p) { v.push((nome, p.clone(), p.metadata().map(|m| m.len()).unwrap_or(0))) }
            continue;
        }
        let mut f = vec![];
        tutti(&p, &mut f, 0);
        let z = dir.join(format!(".{nome}.zip"));
        if !f.iter().any(|x| nuovo(x)) || f.iter().filter_map(|x| x.metadata().ok()).map(|m| m.len()).sum::<u64>() > 6_000_000_000 { continue }
        let fatto = (|| -> Result<u64> {
            let mut w = zip::ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(&z)?));
            for x in &f {
                w.start_file(x.strip_prefix(&u)?.to_string_lossy().replace('\\', "/"), zip::write::SimpleFileOptions::default().large_file(true))?;
                std::io::copy(&mut std::fs::File::open(x)?, &mut w)?;
            }
            w.finish()?;
            Ok(z.metadata()?.len())
        })();
        if let Ok(b) = fatto { v.push((format!("{nome}.zip"), z, b)) }
    }
    v.sort();
    v
}
pub fn mime(n: &str) -> &'static str {
    match n.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
        "png" => "image/png", "jpg" | "jpeg" => "image/jpeg", "webp" => "image/webp", "glb" => "model/gltf-binary", "stl" => "model/stl", "obj" => "model/obj",
        "mp4" => "video/mp4", "webm" => "video/webm", "apk" => "application/vnd.android.package-archive", "pdf" => "application/pdf", "csv" | "txt" | "len" | "zmx" => "text/plain", "zip" => "application/zip", _ => "application/octet-stream",
    }
}
pub fn stato(manuale: impl Fn(&str) -> Option<String>) -> Value {
    json!(PROGRAMMI.iter().map(|p| json!({"id": p.id, "nome": p.nome, "serve_a": p.serve_a, "sito": p.sito, "automatico": cfg!(windows) && !p.winget.is_empty(), "percorso": trova(p.id, manuale(p.id)).map(|x| x.display().to_string())})).collect::<Vec<_>>())
}
/// Installazione con winget, il gestore ufficiale di Windows, che verifica le impronte dei file.
pub fn installa(id: &str) -> Result<Vec<Passo>> {
    let p = PROGRAMMI.iter().find(|p| p.id == id).context("programma sconosciuto")?;
    ensure!(cfg!(windows) && !p.winget.is_empty(), "scaricalo dal sito ufficiale: {}", p.sito);
    let w = std::env::var_os("LOCALAPPDATA").map(|d| Path::new(&d).join("Microsoft/WindowsApps/winget.exe")).filter(|p| p.symlink_metadata().is_ok()).context("manca winget: aggiorna \"Programma di installazione app\" dal Microsoft Store")?;
    Ok(vec![passo(w, &["install", "--id", p.winget, "--exact", "--source", "winget", "--silent", "--disable-interactivity", "--accept-package-agreements", "--accept-source-agreements"])])
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn modelli_completi() {
        for t in TIPI {
            let f = scheletro(t, "Il mio \"gioco\" è 3D", "ab12");
            assert!(f.len() > 1, "{t} vuoto");
            assert!(!guida(t).is_empty() && (*t == "estensione" || !azioni(t).is_empty()), "{t}");
            for (p, x) in &f {
                assert!(percorso_valido(p) && !p.contains('@'), "{t}: {p}");
                for s in ["@NOME@", "@FILE@", "@ID@", "@PAC@", "@UE@"] { assert!(!x.contains(s), "{t}/{p}: {s}"); }
                if p.ends_with(".json") || p.ends_with(".uproject") { serde_json::from_str::<Value>(x).unwrap_or_else(|e| panic!("{t}/{p}: {e}")); }
            }
        }
        assert!(scheletro("godot", "x", "1").iter().any(|f| f.0 == ".github/workflows/costruisci.yml"));
    }
    #[test]
    fn jolly_e_versioni() {
        assert!(somiglia("Blender *", "Blender 4.5") && somiglia("UE_5*", "ue_5.6") && !somiglia("Blender *", "Blend") && somiglia("Godot_v4*win64.exe", "Godot_v4.7-stable_win64.exe"));
        assert!(versione("Blender 4.10") > versione("Blender 4.9"));
    }
    #[tokio::test]
    async fn esecuzione() {
        let d = std::env::temp_dir().join(format!("nostra-off-{}", crate::casuale(4)));
        prepara(&d, &[("a/uno.txt".into(), "1".into()), ("main.py".into(), "x".into())]).unwrap();
        prepara(&d, &[("main.py".into(), "import os,sys\nprint('ciao è')\nopen(os.path.join(os.environ['NOSTRA_USCITA'],'r.png'),'w').write('x')\nsys.exit(int(os.environ.get('ERR','0')))".into())]).unwrap();
        assert!(!d.join("a/uno.txt").exists());
        assert!(prepara(&d, &[("../fuori".into(), "".into())]).is_err());
        let Some(py) = trova("python", None) else { return };
        let t = std::sync::Mutex::new(String::new());
        let ora = SystemTime::now();
        esegui(vec![passo(&py, &["main.py"])], &d, Default::default(), Duration::from_secs(60), |x| t.lock().unwrap().push_str(&x)).await.unwrap();
        assert!(t.lock().unwrap().contains("ciao è"));
        std::fs::create_dir_all(d.join("uscita/gioco/dati")).unwrap();
        std::fs::write(d.join("uscita/gioco/dati/a.bin"), "x").unwrap();
        let r = risultati(&d, ora);
        assert_eq!(r.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["gioco.zip", "r.png"]);
        assert_eq!(zip::ZipArchive::new(std::fs::File::open(&r[0].1).unwrap()).unwrap().by_index(0).unwrap().name(), "gioco/dati/a.bin");
        assert!(esegui(vec![passo(&py, &["-c", "raise SystemExit(3)"])], &d, Default::default(), Duration::from_secs(60), |_| {}).await.unwrap_err().to_string().contains("(3)"));
        // lo stop chiude anche i processi figli
        let n = Arc::new(Notify::new());
        n.notify_one();
        let f = d.join("vivo");
        let cod = format!("import subprocess,sys,time;subprocess.Popen([sys.executable,'-c','import time;time.sleep(3);open(r\"{}\",\"w\")']);time.sleep(30)", f.display());
        let n2 = n.clone();
        n.notified().await;
        tokio::spawn(async move { tokio::time::sleep(Duration::from_secs(1)).await; n2.notify_one() });
        let e = esegui(vec![passo(&py, &["-c", &cod])], &d, n, Duration::from_secs(60), |_| {}).await.unwrap_err();
        assert_eq!(e.to_string(), "interrotto");
        tokio::time::sleep(Duration::from_secs(4)).await;
        assert!(!f.exists(), "il figlio è rimasto vivo");
        let _ = std::fs::remove_dir_all(d);
    }
}
