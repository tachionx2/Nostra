//! Riconosce la lingua di un testo senza usare il modello: i modelli piccoli sbagliano spesso proprio questo.
//! Conta le parole più comuni di ogni lingua; per le scritture non latine guarda i caratteri.

const LINGUE: [(&str, &str, &str); 7] = [
    ("Italian", "italiano", " il lo la le gli un una di che è e per non con come sono più anche della del delle dei nel nella questo questa essere ha hanno ma se si su al alla ai degli quando perché molto ogni suo sua tra così già può cui dove "),
    ("English", "inglese", " the of and to in is that it for with as on are this be by at or from was have has not but they you which their can will an were been its more about into when there what how "),
    ("Spanish", "spagnolo", " el la los las un una de que y en es por para con no se su sus como más pero del al lo este esta son fue ser está están muy también cuando donde porque cada entre sobre hay todo o "),
    ("French", "francese", " le la les un une des de du et est en que qui pour dans pas avec sur au aux ce cette ces il elle ils nous vous sont être plus par ne se son sa ses comme mais ou où très tout aussi leur "),
    ("German", "tedesco", " der die das und ist in den von zu mit nicht auf für ein eine einen dem des sich auch es an als wie bei oder aber wird sind war im zum zur durch nach über mehr kann wenn nur noch "),
    ("Portuguese", "portoghese", " o a os as um uma de que e em é para com não se por do da dos das no na nos nas mais como mas ao seu sua são foi ser está muito também quando onde porque cada entre sobre ou já tem "),
    ("Dutch", "olandese", " de het een en van in is dat op te voor met niet zijn er aan ook als bij maar om door over dit die naar uit wordt worden kan nog wel deze heeft hebben meer dan werd tot "),
];

/// La lingua del testo, con il nome in inglese (come lo capiscono i modelli). `None` se il testo è troppo breve o ambiguo.
pub fn rileva(t: &str) -> Option<&'static str> {
    let campione: String = t.chars().take(6000).collect();
    // Scritture non latine: basta la maggioranza dei caratteri.
    let (mut lat, mut cir, mut cjk, mut kana, mut ara, mut gre, mut han) = (0, 0, 0, 0, 0, 0, 0);
    for c in campione.chars().filter(|c| c.is_alphabetic()) {
        match c as u32 { 0x400..=0x4FF => cir += 1, 0x4E00..=0x9FFF => cjk += 1, 0x3040..=0x30FF => kana += 1, 0x600..=0x6FF => ara += 1, 0x370..=0x3FF => gre += 1, 0xAC00..=0xD7AF => han += 1, _ => lat += 1 }
    }
    let altri = cir + cjk + kana + ara + gre + han;
    if altri > lat && altri >= 6 {
        return Some(if kana * 8 > altri { "Japanese" } else if cjk * 2 > altri { "Chinese" } else if han * 2 > altri { "Korean" } else if cir * 2 > altri { "Russian" } else if ara * 2 > altri { "Arabic" } else { "Greek" });
    }
    let parole: Vec<String> = campione.to_lowercase().split(|c: char| !c.is_alphabetic() && c != '\'').flat_map(|p| p.split('\'').map(String::from).collect::<Vec<_>>()).filter(|p| !p.is_empty()).collect();
    if parole.len() < 5 { return None }
    let mut voti: Vec<(usize, &'static str)> = LINGUE.iter().map(|(nome, _, comuni)| (parole.iter().filter(|p| comuni.contains(&format!(" {p} "))).count(), *nome)).collect();
    voti.sort_by(|a, b| b.0.cmp(&a.0));
    let (primo, secondo) = (voti[0], voti[1]);
    // Serve un distacco netto: italiano, spagnolo e portoghese condividono molte parole.
    if primo.0 >= 3 && primo.0 * 100 >= parole.len() * 8 && primo.0 * 10 >= secondo.0 * 12 { Some(primo.1) } else { None }
}

/// La lingua chiesta in modo esplicito ("in inglese", "in English", "auf Deutsch"...).
pub fn chiesta(t: &str) -> Option<&'static str> {
    let t: String = t.to_lowercase().chars().take(1500).collect();
    const NOMI: [(&str, &str); 14] = [
        ("Italian", r"italiano|italian|italienisch|italien"), ("English", r"inglese|english|anglais|englisch|inglés|ingles"), ("Spanish", r"spagnolo|spanish|español|espagnol|spanisch"),
        ("French", r"francese|french|français|francés|französisch"), ("German", r"tedesco|german|deutsch|allemand|alemán"), ("Portuguese", r"portoghese|portuguese|português|portugais"),
        ("Dutch", r"olandese|dutch|nederlands|néerlandais"), ("Russian", r"russo|russian"), ("Chinese", r"cinese|chinese"), ("Japanese", r"giapponese|japanese"),
        ("Arabic", r"arabo|arabic"), ("Korean", r"coreano|korean"), ("Greek", r"greco|greek"), ("Polish", r"polacco|polish"),
    ];
    // Vale l'ultima lingua nominata dopo "in/to/into/auf/en/al/all'": "traduci dall'italiano in inglese".
    let mut scelta = None;
    for (nome, rx) in NOMI {
        let re = regex::Regex::new(&format!(r"\b(?:in|to|into|auf|en|em|al|all'|nello|in lingua)\s*(?:{rx})\b")).unwrap();
        if let Some(m) = re.find_iter(&t).last() { if scelta.is_none_or(|(p, _)| m.start() > p) { scelta = Some((m.start(), nome)); } }
    }
    scelta.map(|x| x.1)
}

/// Il nome italiano di una lingua, per i messaggi.
pub fn in_italiano(nome: &str) -> String {
    LINGUE.iter().find(|l| l.0 == nome).map(|l| l.1.to_string()).unwrap_or_else(|| nome.to_lowercase())
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn riconosce_le_lingue() {
        for (t, l) in [
            ("Scrivi un manuale di 10 pagine sulla cura delle piante da appartamento", "Italian"),
            ("Le piante da appartamento hanno bisogno di luce, acqua e di un terreno adatto per crescere bene in casa.", "Italian"),
            ("Las plantas de interior necesitan luz, agua y un sustrato adecuado para crecer bien en el hogar durante todo el año.", "Spanish"),
            ("Write a 300 page handbook about the lithography of nanostructures", "English"),
            ("Les plantes d'intérieur ont besoin de lumière et d'eau pour bien pousser dans la maison.", "French"),
            ("Die Zimmerpflanzen brauchen Licht und Wasser, um in der Wohnung gut zu wachsen, und das ist nicht schwer.", "German"),
            ("As plantas de interior precisam de luz e de água para crescer bem em casa, mas não é difícil cuidar delas.", "Portuguese"),
            ("De kamerplanten hebben licht en water nodig om goed te groeien in het huis, en dat is niet moeilijk.", "Dutch"),
            ("Комнатные растения нуждаются в свете и воде", "Russian"), ("室内植物需要光和水才能生长良好", "Chinese"), ("観葉植物は光と水が必要です", "Japanese"),
        ] { assert_eq!(rileva(t), Some(l), "{t}"); }
        assert_eq!(rileva("ok"), None);
        assert_eq!(rileva("def f(x): return x + 1 # 42"), None);
    }
    #[test]
    fn lingua_chiesta() {
        assert_eq!(chiesta("Traduci il documento in inglese"), Some("English"));
        assert_eq!(chiesta("traduci dall'italiano al tedesco"), Some("German"));
        assert_eq!(chiesta("Scrivi un libro in francese sulla cucina italiana"), Some("French"));
        assert_eq!(chiesta("Translate this into Italian please"), Some("Italian"));
        assert_eq!(chiesta("Scrivi un manuale sulla cucina italiana"), None);
        assert_eq!(chiesta("scrivi in inglese e poi traduci in spagnolo"), Some("Spanish"));
        assert_eq!(in_italiano("Spanish"), "spagnolo");
    }
}
