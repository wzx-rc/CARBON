//! Accès au système. Sous Windows : registre, fond d'écran, processus.
//! Ailleurs (développement, tests) : une simulation en mémoire.

use crate::model::{Hive, RawValue};
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::WinPlatform;

pub trait Platform: Send {
    fn name(&self) -> &'static str;
    fn reg_read(&self, hive: Hive, path: &str, name: &str) -> Result<Option<RawValue>>;
    fn reg_write(&self, hive: Hive, path: &str, name: &str, value: &RawValue) -> Result<()>;
    fn reg_delete(&self, hive: Hive, path: &str, name: &str) -> Result<()>;
    /// Noms des valeurs d'une clé (vide si la clé n'existe pas).
    fn reg_list_values(&self, hive: Hive, path: &str) -> Result<Vec<String>>;
    fn wallpaper_get(&self) -> Result<String>;
    fn wallpaper_set(&self, path: &str) -> Result<()>;
    fn process_running(&self, image: &str) -> bool;
    fn process_start(&self, exe: &Path, args: &[String], env: &[(String, String)]) -> Result<()>;
    fn process_stop(&self, image: &str) -> Result<()>;
    /// Prévient Windows et les applis qu'un réglage a changé.
    fn broadcast_settings_change(&self);
    fn restart_explorer(&self) -> Result<()>;
    fn is_elevated(&self) -> bool;
    fn data_dir(&self) -> PathBuf;
    fn create_restore_point(&self, description: &str) -> Result<()>;
    /// Lance Régie à l'ouverture de session (Some) ou retire ce lancement (None).
    fn set_autostart(&self, exe: Option<&Path>) -> Result<()>;
}

/// La plateforme réelle sous Windows, la simulation ailleurs.
pub fn default_platform() -> Box<dyn Platform> {
    #[cfg(windows)]
    {
        Box::new(WinPlatform::new())
    }
    #[cfg(not(windows))]
    {
        Box::new(SimPlatform::new(sim_data_dir()))
    }
}

#[cfg(not(windows))]
fn sim_data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("REGIE_DATA_DIR") {
        return PathBuf::from(d);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    home.join(".local/share/regie")
}

/// Simulation : un faux registre, un faux fond, de faux processus.
pub struct SimPlatform {
    dir: PathBuf,
    inner: Mutex<SimInner>,
}

#[derive(Default)]
struct SimInner {
    reg: BTreeMap<String, RawValue>,
    wallpaper: String,
    running: BTreeSet<String>,
    explorer_restarts: u32,
}

impl SimPlatform {
    pub fn new(dir: PathBuf) -> Self {
        SimPlatform { dir, inner: Mutex::new(SimInner { wallpaper: "C:\\Windows\\Web\\Wallpaper\\Windows\\img0.jpg".into(), ..Default::default() }) }
    }
    fn key(hive: Hive, path: &str, name: &str) -> String {
        format!("{}\\{}\\{}", hive.short(), path.to_lowercase(), name.to_lowercase())
    }
    pub fn explorer_restarts(&self) -> u32 {
        self.inner.lock().unwrap().explorer_restarts
    }
    pub fn seed_reg(&self, hive: Hive, path: &str, name: &str, v: RawValue) {
        self.inner.lock().unwrap().reg.insert(Self::key(hive, path, name), v);
    }
}

impl Platform for SimPlatform {
    fn name(&self) -> &'static str {
        "simulation"
    }
    fn reg_read(&self, hive: Hive, path: &str, name: &str) -> Result<Option<RawValue>> {
        Ok(self.inner.lock().unwrap().reg.get(&Self::key(hive, path, name)).cloned())
    }
    fn reg_write(&self, hive: Hive, path: &str, name: &str, value: &RawValue) -> Result<()> {
        self.inner.lock().unwrap().reg.insert(Self::key(hive, path, name), value.clone());
        Ok(())
    }
    fn reg_delete(&self, hive: Hive, path: &str, name: &str) -> Result<()> {
        self.inner.lock().unwrap().reg.remove(&Self::key(hive, path, name));
        Ok(())
    }
    fn reg_list_values(&self, hive: Hive, path: &str) -> Result<Vec<String>> {
        let prefix = format!("{}\\{}\\", hive.short(), path.to_lowercase());
        let inner = self.inner.lock().unwrap();
        Ok(inner.reg.keys().filter_map(|k| k.strip_prefix(&prefix)).filter(|rest| !rest.contains('\\')).map(|s| s.to_string()).collect())
    }
    fn wallpaper_get(&self) -> Result<String> {
        Ok(self.inner.lock().unwrap().wallpaper.clone())
    }
    fn wallpaper_set(&self, path: &str) -> Result<()> {
        self.inner.lock().unwrap().wallpaper = path.into();
        Ok(())
    }
    fn process_running(&self, image: &str) -> bool {
        self.inner.lock().unwrap().running.contains(&image.to_lowercase())
    }
    fn process_start(&self, exe: &Path, _args: &[String], _env: &[(String, String)]) -> Result<()> {
        self.inner.lock().unwrap().running.insert(crate::model::image_name(exe));
        Ok(())
    }
    fn process_stop(&self, image: &str) -> Result<()> {
        self.inner.lock().unwrap().running.remove(&image.to_lowercase());
        Ok(())
    }
    fn broadcast_settings_change(&self) {}
    fn restart_explorer(&self) -> Result<()> {
        self.inner.lock().unwrap().explorer_restarts += 1;
        Ok(())
    }
    fn is_elevated(&self) -> bool {
        true
    }
    fn data_dir(&self) -> PathBuf {
        self.dir.clone()
    }
    fn create_restore_point(&self, _description: &str) -> Result<()> {
        Ok(())
    }
    fn set_autostart(&self, _exe: Option<&Path>) -> Result<()> {
        Ok(())
    }
}
