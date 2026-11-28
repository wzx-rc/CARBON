//! regie-ctl.exe : piloter Régie en ligne de commande, sans l'interface.
//!
//!   regie-ctl status                    état complet (JSON)
//!   regie-ctl master on|off             interrupteur principal
//!   regie-ctl module <id> on|off        un module (appearance, wallpaper, bar, ile, dock, start, explorer…)
//!   regie-ctl source <clé> [chemin]     bar | pulsar | taskmgr | windhawk ; sans chemin : efface
//!   regie-ctl accent <#RRGGBB>
//!   regie-ctl palette <Carbone|DarkMatte|WhiteMatte>
//!   regie-ctl journal [n]               les n dernières lignes du journal (200 par défaut)
//!
//! Comme l'outil demande les droits administrateur, Windows peut l'ouvrir dans une
//! console à part : la sortie est donc aussi écrite dans
//! %LOCALAPPDATA%\Regie\ctl-sortie.txt, et chaque commande est inscrite au journal.
//!
//! Depuis PowerShell, n'utilise pas `Start-Process -Wait` : il attendrait aussi la barre et
//! Pulsar, que Régie lance. Prends `(Start-Process … -PassThru).WaitForExit()`.
//!
//! L'interface garde son état en mémoire : ferme Régie avant de piloter (sinon la
//! commande est refusée, sauf avec --force), puis rouvre-la.

use regie_core::journal::tag;
use regie_core::{default_platform, Engine, Palette, Report};

const USAGE: &str = "Usage : regie-ctl [--force] status | master on|off | module <id> on|off | source <clé> [chemin] | accent <#RRGGBB> | palette <nom> | journal [n]";

fn on_off(s: Option<&String>) -> Result<bool, String> {
    match s.map(|s| s.to_lowercase()).as_deref() {
        Some("on") | Some("1") | Some("true") => Ok(true),
        Some("off") | Some("0") | Some("false") => Ok(false),
        _ => Err(format!("on ou off attendu.\n{USAGE}")),
    }
}

fn render(r: &Report) -> String {
    r.notes.iter().map(|n| format!("[{}] {}\n", tag(n.level), n.text)).collect()
}

fn run(args: &[String], force: bool) -> Result<(String, bool), String> {
    let mut e = Engine::open(default_platform()).map_err(|e| format!("Impossible d'ouvrir l'état : {e:#}"))?;
    let cmd = args.first().map(String::as_str).unwrap_or("");
    let read_only = matches!(cmd, "status" | "journal");
    if !read_only && !force && e.platform().process_running("regie.exe") {
        return Err("Régie est ouverte : ferme-la d'abord (ou ajoute --force), sinon elle écrasera ce changement.".into());
    }
    let report = match cmd {
        "status" => {
            let text = serde_json::to_string_pretty(&e.view()).map_err(|e| e.to_string())?;
            return Ok((text + "\n", false));
        }
        "journal" => {
            let n = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(200);
            return Ok((e.journal().tail(n).join("\n") + "\n", false));
        }
        "master" => e.set_master(on_off(args.get(1))?),
        "module" => {
            let id = args.get(1).ok_or(USAGE)?;
            e.set_module(id, on_off(args.get(2))?)
        }
        "source" => {
            let key = args.get(1).ok_or(USAGE)?;
            if !matches!(key.as_str(), "bar" | "pulsar" | "taskmgr" | "windhawk") {
                return Err(format!("Source inconnue : {key} (bar, pulsar, taskmgr, windhawk)"));
            }
            e.set_source(key, args.get(2).map(String::as_str).unwrap_or(""))
        }
        "accent" => e.set_accent(args.get(1).ok_or(USAGE)?),
        "palette" => {
            let name = args.get(1).ok_or(USAGE)?;
            let p: Palette = serde_json::from_value(serde_json::Value::String(name.clone()))
                .map_err(|_| format!("Palette inconnue : {name} (Carbone, DarkMatte, WhiteMatte)"))?;
            e.set_palette(p)
        }
        _ => return Err(USAGE.into()),
    };
    let v = e.view();
    let applied: Vec<&str> = v.modules.iter().filter(|m| m.applied).map(|m| m.id).collect();
    let text = format!(
        "{}Thème {} ; modules appliqués : {}\n",
        render(&report),
        if v.master { "actif" } else { "coupé" },
        if applied.is_empty() { "aucun".to_string() } else { applied.join(", ") }
    );
    Ok((text, report.has_errors()))
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let force = args.iter().any(|a| a == "--force");
    args.retain(|a| a != "--force");
    let (text, failed) = match run(&args, force) {
        Ok(x) => x,
        Err(e) => (format!("[erreur] {e}\n"), true),
    };
    print!("{text}");
    let out = default_platform().data_dir().join("ctl-sortie.txt");
    let _ = std::fs::create_dir_all(out.parent().unwrap_or(std::path::Path::new(".")));
    let _ = std::fs::write(&out, format!("regie-ctl {}\n{text}", args.join(" ")));
    std::process::exit(if failed { 1 } else { 0 });
}
