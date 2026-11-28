//! Le journal : une trace texte de tout ce que fait Régie, pour comprendre
//! après coup pourquoi une activation a échoué.
//!
//! Fichier : `<dossier de données>\journal.log` (sur Windows,
//! `%LOCALAPPDATA%\Regie\journal.log`). Une ligne par évènement, horodatée en UTC.
//! Au-delà de 1 Mo, le fichier passe en `journal.1.log` et un nouveau commence :
//! on garde donc toujours entre 1 et 2 Mo d'historique.

use crate::engine::{NoteLevel, Report};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Debug)]
pub struct Journal {
    path: PathBuf,
}

impl Journal {
    pub fn new(dir: &Path) -> Self {
        Journal { path: dir.join("journal.log") }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn previous(&self) -> PathBuf {
        self.path.with_file_name("journal.1.log")
    }

    /// Ajoute une ligne. Un journal qui ne s'écrit pas ne doit jamais bloquer Régie :
    /// les erreurs d'écriture sont ignorées.
    pub fn line(&self, level: &str, text: &str) {
        if std::fs::metadata(&self.path).map_or(false, |m| m.len() > MAX_BYTES) {
            let _ = std::fs::rename(&self.path, self.previous());
        }
        let mut out = String::new();
        // Une note sur plusieurs lignes reste lisible : les suites sont indentées.
        for (i, part) in text.lines().enumerate() {
            if i == 0 {
                out.push_str(&format!("{} [{level}] {part}\n", now_utc()));
            } else {
                out.push_str(&format!("    {part}\n"));
            }
        }
        if out.is_empty() {
            out = format!("{} [{level}]\n", now_utc());
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&self.path) {
            let _ = f.write_all(out.as_bytes());
        }
    }

    /// Une commande et tout ce qu'elle a produit.
    pub fn command(&self, what: &str, r: &Report) {
        let verdict = if r.has_errors() {
            "ÉCHEC"
        } else if r.notes.iter().any(|n| n.level == NoteLevel::Warn) {
            "avec avertissements"
        } else {
            "ok"
        };
        self.line("cmd", &format!("{what} : {verdict}"));
        for n in &r.notes {
            self.line(tag(n.level), &format!("  {}", n.text));
        }
    }

    /// Les `n` dernières lignes (ancien fichier compris si besoin), les plus récentes à la fin.
    pub fn tail(&self, n: usize) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for p in [self.previous(), self.path.clone()] {
            if let Ok(text) = std::fs::read_to_string(&p) {
                lines.extend(text.lines().map(str::to_string));
            }
        }
        let skip = lines.len().saturating_sub(n);
        lines.split_off(skip)
    }
}

pub fn tag(l: NoteLevel) -> &'static str {
    match l {
        NoteLevel::Info => "info",
        NoteLevel::Warn => "attention",
        NoteLevel::Error => "erreur",
    }
}

/// Date et heure UTC au format ISO 8601, sans dépendance externe.
pub fn now_utc() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Conversion jours depuis 1970 -> date civile (algorithme de Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}
