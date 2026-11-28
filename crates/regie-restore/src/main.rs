//! regie-restore.exe : la sortie de secours.
//! Fonctionne même si l'interface de Régie ne s'ouvre plus : relit l'état
//! enregistré, retire toutes les personnalisations et coupe l'interrupteur maître.
//! Un journal est écrit dans %LOCALAPPDATA%\Regie\restauration.log, et le détail dans journal.log.

use regie_core::{default_platform, Engine, NoteLevel};
use std::io::Write;

fn main() {
    let mut engine = match Engine::open(default_platform()) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("Régie : impossible d'ouvrir l'état enregistré : {e:#}");
            std::process::exit(2);
        }
    };
    let report = engine.panic();
    let log = engine.state_path().with_file_name("restauration.log");
    let mut text = String::from("Restauration Régie\n");
    for n in &report.notes {
        let tag = match n.level {
            NoteLevel::Info => "info",
            NoteLevel::Warn => "attention",
            NoteLevel::Error => "erreur",
        };
        text.push_str(&format!("[{tag}] {}\n", n.text));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log) {
        let _ = f.write_all(text.as_bytes());
    }
    println!("{text}");
    std::process::exit(if report.has_errors() { 1 } else { 0 });
}
