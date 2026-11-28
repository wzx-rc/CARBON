//! Le moteur : applique, retire, garde la trace de l'état d'origine.

use crate::catalog::{self, Group, Impact};
use crate::journal::Journal;
use crate::model::{image_name, parse_hex, Action, Original, Palette, State};
use crate::platform::Platform;
use anyhow::{Context, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NoteLevel {
    Info,
    Warn,
    Error,
}

#[derive(Clone, Debug, Serialize)]
pub struct Note {
    pub level: NoteLevel,
    pub text: String,
}

/// Ce qu'une opération a produit, pour l'afficher à l'utilisateur.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Report {
    pub notes: Vec<Note>,
}

impl Report {
    fn info(&mut self, t: impl Into<String>) {
        self.notes.push(Note { level: NoteLevel::Info, text: t.into() });
    }
    fn warn(&mut self, t: impl Into<String>) {
        self.notes.push(Note { level: NoteLevel::Warn, text: t.into() });
    }
    fn error(&mut self, t: impl Into<String>) {
        self.notes.push(Note { level: NoteLevel::Error, text: t.into() });
    }
    pub fn has_errors(&self) -> bool {
        self.notes.iter().any(|n| n.level == NoteLevel::Error)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ModuleView {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub group: Group,
    pub group_label: &'static str,
    pub icon: &'static str,
    pub impact: Impact,
    pub wired: bool,
    pub enabled: bool,
    pub applied: bool,
    /// Raison pour laquelle le module ne peut pas s'appliquer, s'il y en a une.
    pub blocked: Option<String>,
}

/// Tout ce dont l'interface a besoin.
#[derive(Clone, Debug, Serialize)]
pub struct View {
    pub master: bool,
    pub platform: &'static str,
    pub elevated: bool,
    pub palette: Palette,
    pub accent: String,
    pub sources: std::collections::BTreeMap<String, String>,
    pub autostart: bool,
    pub modules: Vec<ModuleView>,
    pub active: usize,
    pub wired: usize,
    pub data_dir: String,
    pub journal_path: String,
}

pub struct Engine {
    platform: Box<dyn Platform>,
    pub state: State,
    path: PathBuf,
    journal: Journal,
}

impl Engine {
    /// Ouvre l'état enregistré (ou en crée un neuf).
    pub fn open(platform: Box<dyn Platform>) -> Result<Self> {
        let dir = platform.data_dir();
        std::fs::create_dir_all(&dir).with_context(|| format!("Création de {}", dir.display()))?;
        let path = dir.join("state.json");
        let journal = Journal::new(&dir);
        let state = match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
                // État illisible : on le garde de côté plutôt que de l'écraser.
                let _ = std::fs::copy(&path, dir.join("state.corrompu.json"));
                journal.line("erreur", &format!("state.json illisible ({e}) : copié en state.corrompu.json, état remis à zéro"));
                State::default()
            }),
            Err(_) => State::default(),
        };
        journal.line(
            "info",
            &format!(
                "Ouverture du moteur (v{}, {}, {}) : thème {}, modules appliqués : {}",
                env!("CARGO_PKG_VERSION"),
                platform.name(),
                if platform.is_elevated() { "admin" } else { "sans droits admin" },
                if state.master { "actif" } else { "coupé" },
                if state.applied.is_empty() { "aucun".to_string() } else { state.applied.keys().cloned().collect::<Vec<_>>().join(", ") },
            ),
        );
        let mut engine = Engine { platform, state, path, journal };
        for def in catalog::catalog() {
            engine.state.enabled.entry(def.id.to_string()).or_insert(def.default_on);
        }
        Ok(engine)
    }

    pub fn platform(&self) -> &dyn Platform {
        self.platform.as_ref()
    }

    pub fn state_path(&self) -> &Path {
        &self.path
    }

    pub fn journal(&self) -> &Journal {
        &self.journal
    }

    /// Inscrit une commande et son rapport au journal, puis rend le rapport.
    fn done(&self, what: impl AsRef<str>, r: Report) -> Report {
        self.journal.command(what.as_ref(), &r);
        r
    }

    fn save(&self) -> Result<()> {
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&self.state)?)?;
        std::fs::rename(&tmp, &self.path)?;
        Ok(())
    }

    fn save_or_note(&self, r: &mut Report) {
        if let Err(e) = self.save() {
            r.error(format!("Impossible d'enregistrer l'état : {e:#}"));
        }
    }

    fn blocked_reason(&self, id: &str) -> Option<String> {
        let def = catalog::find(id)?;
        if def.wired && def.needs_admin && !self.platform.is_elevated() {
            return Some("Demande les droits administrateur : relance Régie en admin.".into());
        }
        catalog::actions(id, &self.state.settings, &self.platform.data_dir(), self.platform.as_ref()).err()
    }

    pub fn view(&self) -> View {
        let modules: Vec<ModuleView> = catalog::catalog()
            .iter()
            .map(|d| ModuleView {
                id: d.id,
                name: d.name,
                desc: d.desc,
                group: d.group,
                group_label: catalog::group_label(d.group),
                icon: d.icon,
                impact: d.impact,
                wired: d.wired,
                enabled: *self.state.enabled.get(d.id).unwrap_or(&false),
                applied: self.state.applied.contains_key(d.id),
                blocked: self.blocked_reason(d.id),
            })
            .collect();
        View {
            master: self.state.master,
            platform: self.platform.name(),
            elevated: self.platform.is_elevated(),
            palette: self.state.settings.palette,
            accent: self.state.settings.accent.clone(),
            sources: self.state.settings.sources.clone(),
            autostart: self.state.settings.autostart,
            active: modules.iter().filter(|m| m.applied).count(),
            wired: modules.iter().filter(|m| m.wired).count(),
            modules,
            data_dir: self.platform.data_dir().display().to_string(),
            journal_path: self.journal.path().display().to_string(),
        }
    }

    // ---------- Opérations de base ----------

    fn capture(&self, action: &Action) -> Result<Original> {
        Ok(match action {
            Action::Reg { hive, path, name, .. } | Action::RegDelete { hive, path, name } => Original::Reg {
                hive: *hive,
                path: path.clone(),
                name: name.clone(),
                prev: self.platform.reg_read(*hive, path, name)?,
            },
            Action::Wallpaper { .. } => Original::Wallpaper { prev: self.platform.wallpaper_get()? },
            Action::Process { exe, .. } => {
                let image = image_name(exe);
                Original::Process { was_running: self.platform.process_running(&image), image }
            }
            Action::OwnedFile { path, .. } => Original::Owned { path: path.display().to_string() },
        })
    }

    fn perform(&self, action: &Action) -> Result<()> {
        match action {
            Action::Reg { hive, path, name, value } => self.platform.reg_write(*hive, path, name, value),
            Action::RegDelete { hive, path, name } => self.platform.reg_delete(*hive, path, name),
            Action::Wallpaper { path } => {
                let dir = self.platform.data_dir();
                crate::wallpaper::ensure(&dir, self.state.settings.palette)?;
                self.platform.wallpaper_set(&path.display().to_string())
            }
            Action::Process { exe, args, env } => {
                if self.platform.process_running(&image_name(exe)) {
                    Ok(())
                } else {
                    self.platform.process_start(exe, args, env)
                }
            }
            Action::OwnedFile { path, contents } => {
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                std::fs::write(path, contents).with_context(|| format!("Écriture de {}", path.display()))
            }
        }
    }

    fn restore(&self, o: &Original) -> Result<()> {
        match o {
            Original::Reg { hive, path, name, prev: Some(v) } => self.platform.reg_write(*hive, path, name, v),
            Original::Reg { hive, path, name, prev: None } => self.platform.reg_delete(*hive, path, name),
            Original::Wallpaper { prev } => self.platform.wallpaper_set(prev),
            Original::Process { image, was_running } => {
                if *was_running {
                    Ok(())
                } else {
                    self.platform.process_stop(image)
                }
            }
            Original::Owned { path } => match std::fs::remove_file(path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
                _ => Ok(()),
            },
        }
    }

    /// Applique un module. L'original de chaque cible est capturé et enregistré
    /// AVANT d'y toucher, pour qu'un plantage en plein milieu reste réversible.
    fn apply_module(&mut self, id: &str, r: &mut Report) -> bool {
        if let Some(reason) = self.blocked_reason(id) {
            self.journal.line("détail", &format!("{} bloqué : {reason}", name_of(id)));
            r.warn(format!("{} : {reason}", name_of(id)));
            return false;
        }
        let actions = match catalog::actions(id, &self.state.settings, &self.platform.data_dir(), self.platform.as_ref()) {
            Ok(a) => a,
            Err(e) => {
                self.journal.line("détail", &format!("{} : actions impossibles à préparer : {e}", name_of(id)));
                r.warn(format!("{} : {e}", name_of(id)));
                return false;
            }
        };
        self.journal.line("détail", &format!("{} : application de {} action(s)", name_of(id), actions.len()));
        let mut ok = true;
        for action in &actions {
            let target = action.target();
            self.journal.line("détail", &format!("  {} -> {target}", name_of(id)));
            let known = self.state.applied.get(id).map_or(false, |v| v.iter().any(|o| o.target() == target));
            if !known {
                match self.capture(action) {
                    Ok(orig) => {
                        self.state.applied.entry(id.to_string()).or_default().push(orig);
                        self.save_or_note(r);
                    }
                    Err(e) => {
                        r.error(format!("{} : lecture de l'état d'origine impossible, rien n'a été modifié ({e:#})", name_of(id)));
                        ok = false;
                        break;
                    }
                }
            }
            if let Err(e) = self.perform(action) {
                r.error(format!("{} : {e:#}", name_of(id)));
                ok = false;
                break;
            }
        }
        if !ok {
            // Échec partiel : on remet ce qui a déjà été touché.
            self.journal.line("détail", &format!("{} : échec, retour à l'état d'origine", name_of(id)));
            self.revert_module(id, r);
        } else {
            self.journal.line("détail", &format!("{} : appliqué", name_of(id)));
        }
        ok
    }

    fn already_original(&self, o: &Original) -> bool {
        match o {
            Original::Reg { hive, path, name, prev } => {
                self.platform.reg_read(*hive, path, name).map_or(false, |now| &now == prev)
            }
            _ => false,
        }
    }

    /// Retire un module en rejouant ses originaux à l'envers.
    fn revert_module(&mut self, id: &str, r: &mut Report) -> bool {
        let Some(originals) = self.state.applied.remove(id) else { return true };
        self.journal.line("détail", &format!("{} : retrait ({} élément(s) à restaurer)", name_of(id), originals.len()));
        let mut failed = Vec::new();
        for o in originals.iter().rev() {
            // Rien à remettre si la cible a déjà sa valeur d'origine (écriture qui avait
            // échoué, par exemple sur une valeur protégée par Windows).
            if self.already_original(o) {
                continue;
            }
            if let Err(e) = self.restore(o) {
                r.error(format!("{} : restauration incomplète ({e:#})", name_of(id)));
                failed.push(o.clone());
            }
        }
        if !failed.is_empty() {
            failed.reverse();
            self.state.applied.insert(id.to_string(), failed);
        }
        self.save_or_note(r);
        self.state.applied.get(id).is_none()
    }

    fn finish(&self, touched: &[&str], r: &mut Report) {
        if touched.is_empty() {
            return;
        }
        self.platform.broadcast_settings_change();
        let need_explorer = touched.iter().any(|id| catalog::find(id).map_or(false, |d| d.impact == Impact::Explorer));
        if need_explorer {
            match self.platform.restart_explorer() {
                Ok(()) => r.info("Explorateur relancé pour appliquer les changements."),
                Err(e) => r.error(format!("{e:#}")),
            }
        }
        let need_reboot = touched.iter().any(|id| catalog::find(id).map_or(false, |d| d.impact == Impact::Reboot));
        if need_reboot {
            r.warn("Certains changements seront visibles après un redémarrage de Windows.");
        }
    }

    // ---------- Commandes ----------

    /// L'interrupteur maître.
    pub fn set_master(&mut self, on: bool) -> Report {
        let mut r = Report::default();
        self.state.master = on;
        self.save_or_note(&mut r);
        let mut touched = Vec::new();
        if on {
            for def in catalog::catalog() {
                let wanted = *self.state.enabled.get(def.id).unwrap_or(&false);
                if wanted && def.wired && !self.state.applied.contains_key(def.id) && self.apply_module(def.id, &mut r) {
                    touched.push(def.id);
                }
            }
            r.info(format!("Thème activé : {} modules appliqués.", self.state.applied.len()));
        } else {
            touched = self.revert_everything(&mut r);
            r.info("Thème coupé : Windows est revenu à son état d'origine.");
        }
        self.finish(&touched, &mut r);
        self.done(format!("Interrupteur principal {}", if on { "ON" } else { "OFF" }), r)
    }

    fn revert_everything(&mut self, r: &mut Report) -> Vec<&'static str> {
        let ids: Vec<String> = self.state.applied.keys().cloned().collect();
        let mut touched = Vec::new();
        // Ordre inverse du catalogue : les derniers appliqués partent en premier.
        for def in catalog::catalog().iter().rev() {
            if ids.iter().any(|i| i == def.id) {
                self.revert_module(def.id, r);
                touched.push(def.id);
            }
        }
        // Modules qui ne sont plus au catalogue : on les restaure quand même.
        for id in ids {
            if catalog::find(&id).is_none() {
                self.revert_module(&id, r);
            }
        }
        touched
    }

    /// Coupure d'urgence : tout retirer, couper le maître.
    pub fn panic(&mut self) -> Report {
        let mut r = Report::default();
        self.state.master = false;
        let touched = self.revert_everything(&mut r);
        self.save_or_note(&mut r);
        self.finish(&touched, &mut r);
        r.info("Coupure d'urgence : toutes les personnalisations sont retirées.");
        self.done("Coupure d'urgence", r)
    }

    pub fn set_module(&mut self, id: &str, on: bool) -> Report {
        let mut r = Report::default();
        let what = format!("Module {id} {}", if on { "ON" } else { "OFF" });
        let Some(def) = catalog::find(id) else {
            r.error(format!("Module inconnu : {id}"));
            return self.done(what, r);
        };
        self.state.enabled.insert(id.to_string(), on);
        self.save_or_note(&mut r);
        if !self.state.master {
            r.info(format!("{} sera appliqué à la prochaine activation du thème.", def.name));
            return self.done(what, r);
        }
        let changed = if on { self.apply_module(id, &mut r) } else { self.revert_module(id, &mut r) };
        if changed {
            self.finish(&[def.id], &mut r);
        }
        self.done(what, r)
    }

    fn reapply_if_applied(&mut self, ids: &[&'static str], r: &mut Report) {
        let mut touched = Vec::new();
        for id in ids {
            if self.state.master && self.state.applied.contains_key(*id) && self.apply_module(id, r) {
                touched.push(*id);
            }
        }
        self.finish(&touched, r);
    }

    /// Pulsar lit sa palette au lancement : on le relance pour qu'il la prenne.
    fn restart_if_applied(&mut self, id: &str, r: &mut Report) {
        if self.state.master && self.state.applied.contains_key(id) {
            self.revert_module(id, r);
            self.apply_module(id, r);
        }
    }

    pub fn set_palette(&mut self, p: Palette) -> Report {
        let mut r = Report::default();
        self.state.settings.palette = p;
        self.save_or_note(&mut r);
        self.restart_if_applied("ile", &mut r);
        self.reapply_if_applied(&["appearance", "wallpaper", "bar", "dock", "start", "explorer"], &mut r);
        self.done(format!("Palette {p:?}"), r)
    }

    pub fn set_accent(&mut self, hex: &str) -> Report {
        let mut r = Report::default();
        if parse_hex(hex).is_none() {
            r.error(format!("Couleur invalide : {hex}"));
            return self.done(format!("Accent {hex}"), r);
        }
        self.state.settings.accent = hex.to_uppercase();
        self.save_or_note(&mut r);
        self.restart_if_applied("ile", &mut r);
        self.reapply_if_applied(&["appearance"], &mut r);
        self.done(format!("Accent {hex}"), r)
    }

    pub fn set_source(&mut self, key: &str, path: &str) -> Report {
        let mut r = Report::default();
        let path = path.trim().trim_matches('"').to_string();
        if path.is_empty() {
            self.state.settings.sources.remove(key);
        } else {
            self.state.settings.sources.insert(key.to_string(), path.clone());
        }
        self.save_or_note(&mut r);
        let module = match key {
            "bar" => "bar",
            "pulsar" => "ile",
            "taskmgr" => "taskmgr",
            "windhawk" => {
                self.reapply_if_applied(&["dock", "start", "explorer"], &mut r);
                return self.done(format!("Source {key} = {path:?}"), r);
            }
            _ => return self.done(format!("Source {key} = {path:?}"), r),
        };
        // Un chemin changé : on retire l'ancienne version puis on applique la nouvelle.
        if self.state.applied.contains_key(module) {
            self.revert_module(module, &mut r);
            if self.state.master && *self.state.enabled.get(module).unwrap_or(&false) {
                self.apply_module(module, &mut r);
            }
            self.finish(&[catalog::find(module).map(|d| d.id).unwrap_or("bar")], &mut r);
        }
        self.done(format!("Source {key} = {path:?}"), r)
    }

    pub fn set_autostart(&mut self, on: bool, exe: &Path) -> Report {
        let mut r = Report::default();
        match self.platform.set_autostart(if on { Some(exe) } else { None }) {
            Ok(()) => {
                self.state.settings.autostart = on;
                self.save_or_note(&mut r);
                r.info(if on { "Régie se lancera à l'ouverture de session." } else { "Régie ne se lance plus au démarrage." });
            }
            Err(e) => r.error(format!("{e:#}")),
        }
        self.done(format!("Lancement automatique {}", if on { "ON" } else { "OFF" }), r)
    }

    pub fn restore_point(&mut self) -> Report {
        let mut r = Report::default();
        match self.platform.create_restore_point("Regie") {
            Ok(()) => r.info("Point de restauration créé."),
            Err(e) => r.error(format!(
                "{e:#}. Vérifie que la protection du système est activée sur C: (Windows n'en crée qu'un par 24 h)."
            )),
        }
        self.done("Point de restauration", r)
    }

    /// À l'ouverture de session : les réglages du registre sont toujours là,
    /// mais les applis (barre, Pulsar) doivent être relancées. On rejoue les
    /// modules appliqués, sans redémarrer l'Explorateur.
    pub fn resume(&mut self) -> Report {
        let mut r = Report::default();
        if !self.state.master {
            return self.done("Reprise à l'ouverture de session (thème coupé, rien à faire)", r);
        }
        let ids: Vec<String> = self.state.applied.keys().cloned().collect();
        for id in ids {
            // Un module retiré du catalogue ou débranché depuis : on le retire proprement.
            if catalog::find(&id).map_or(true, |d| !d.wired) {
                self.revert_module(&id, &mut r);
            } else {
                self.apply_module(&id, &mut r);
            }
        }
        self.platform.broadcast_settings_change();
        self.done("Reprise à l'ouverture de session", r)
    }

    // ---------- Garde anti-plantage ----------

    /// À appeler au lancement. Si les deux lancements précédents ne sont jamais
    /// arrivés à « stable », on considère que le thème fait planter le PC et on coupe tout.
    pub fn boot_guard(&mut self) -> Option<Report> {
        let tripped = self.state.unclean_starts >= 2 && !self.state.applied.is_empty();
        if self.state.unclean_starts > 0 {
            self.journal.line(
                "attention",
                &format!("Le lancement précédent n'est pas arrivé à « stable » ({} de suite)", self.state.unclean_starts),
            );
        }
        let out = if tripped {
            let mut r = self.panic();
            r.warn("Deux démarrages instables de suite : Régie a remis Windows d'origine par sécurité.");
            self.journal.line("attention", "Garde anti-plantage déclenchée : tout a été retiré");
            Some(r)
        } else {
            None
        };
        self.state.unclean_starts += 1;
        let _ = self.save();
        out
    }

    /// À appeler une fois le système stable (quelques minutes après le lancement) ou à la fermeture.
    pub fn mark_stable(&mut self) {
        if self.state.unclean_starts != 0 {
            self.state.unclean_starts = 0;
            let _ = self.save();
            self.journal.line("info", "Démarrage stable");
        }
    }
}

fn name_of(id: &str) -> &str {
    catalog::find(id).map(|d| d.name).unwrap_or(id)
}
