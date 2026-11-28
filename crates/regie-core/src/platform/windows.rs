//! Implémentation Windows : registre (winreg), API Win32, outils système.

use super::Platform;
use crate::model::{Hive, RawValue};
use anyhow::{anyhow, Context, Result};
use std::io::ErrorKind;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::Shell::IsUserAnAdmin;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SendMessageTimeoutW, SystemParametersInfoW, HWND_BROADCAST, SMTO_ABORTIFHUNG, SPIF_SENDCHANGE,
    SPIF_UPDATEINIFILE, SPI_GETDESKWALLPAPER, SPI_SETDESKWALLPAPER, WM_SETTINGCHANGE,
};
use winreg::enums::*;
use winreg::{RegKey, RegValue};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DETACHED_PROCESS: u32 = 0x0000_0008;

pub struct WinPlatform {
    data_dir: PathBuf,
}

impl WinPlatform {
    pub fn new() -> Self {
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        WinPlatform { data_dir: base.join("Regie") }
    }
}

impl Default for WinPlatform {
    fn default() -> Self {
        Self::new()
    }
}

fn root(hive: Hive) -> RegKey {
    RegKey::predef(match hive {
        Hive::CurrentUser => HKEY_CURRENT_USER,
        Hive::LocalMachine => HKEY_LOCAL_MACHINE,
    })
}

fn to_regtype(kind: u32) -> RegType {
    match kind {
        1 => REG_SZ,
        2 => REG_EXPAND_SZ,
        3 => REG_BINARY,
        4 => REG_DWORD,
        7 => REG_MULTI_SZ,
        11 => REG_QWORD,
        _ => REG_NONE,
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn hidden(cmd: &str) -> Command {
    let mut c = Command::new(cmd);
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

fn run(cmd: &mut Command, what: &str) -> Result<String> {
    let out = cmd.output().with_context(|| format!("Impossible de lancer {what}"))?;
    let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    if out.status.success() {
        Ok(text)
    } else {
        Err(anyhow!("{what} a échoué : {}", text.trim()))
    }
}

impl Platform for WinPlatform {
    fn name(&self) -> &'static str {
        "windows"
    }

    fn reg_read(&self, hive: Hive, path: &str, name: &str) -> Result<Option<RawValue>> {
        let key = match root(hive).open_subkey_with_flags(path, KEY_READ) {
            Ok(k) => k,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e).with_context(|| format!("Lecture de {}\\{path}", hive.short())),
        };
        match key.get_raw_value(name) {
            Ok(v) => Ok(Some(RawValue { kind: v.vtype as u32, bytes: v.bytes })),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e).with_context(|| format!("Lecture de {name}")),
        }
    }

    fn reg_write(&self, hive: Hive, path: &str, name: &str, value: &RawValue) -> Result<()> {
        let (key, _) = root(hive)
            .create_subkey(path)
            .with_context(|| format!("Accès refusé à {}\\{path}", hive.short()))?;
        let v = RegValue { bytes: value.bytes.clone(), vtype: to_regtype(value.kind) };
        key.set_raw_value(name, &v).with_context(|| format!("Écriture de {}\\{path}\\{name} refusée", hive.short()))?;
        Ok(())
    }

    fn reg_delete(&self, hive: Hive, path: &str, name: &str) -> Result<()> {
        let key = match root(hive).open_subkey_with_flags(path, KEY_SET_VALUE) {
            Ok(k) => k,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e).with_context(|| format!("Accès refusé à {}\\{path}", hive.short())),
        };
        match key.delete_value(name) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e).with_context(|| format!("Suppression de {}\\{path}\\{name} refusée", hive.short())),
        }
    }

    fn reg_list_values(&self, hive: Hive, path: &str) -> Result<Vec<String>> {
        let key = match root(hive).open_subkey_with_flags(path, KEY_READ) {
            Ok(k) => k,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e).with_context(|| format!("Lecture de {}\\{path}", hive.short())),
        };
        Ok(key.enum_values().filter_map(|v| v.ok().map(|(name, _)| name)).collect())
    }

    fn wallpaper_get(&self) -> Result<String> {
        let mut buf = [0u16; 1024];
        let ok = unsafe {
            SystemParametersInfoW(SPI_GETDESKWALLPAPER, buf.len() as u32, buf.as_mut_ptr().cast(), 0)
        };
        if ok == 0 {
            return Err(anyhow!("Impossible de lire le fond d'écran actuel"));
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Ok(String::from_utf16_lossy(&buf[..len]))
    }

    fn wallpaper_set(&self, path: &str) -> Result<()> {
        let mut w = wide(path);
        let ok = unsafe {
            SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, w.as_mut_ptr().cast(), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE)
        };
        if ok == 0 {
            Err(anyhow!("Windows a refusé le fond d'écran {path}"))
        } else {
            Ok(())
        }
    }

    fn process_running(&self, image: &str) -> bool {
        let filter = format!("IMAGENAME eq {image}");
        match hidden("tasklist").args(["/FI", &filter, "/NH", "/FO", "CSV"]).output() {
            Ok(out) => String::from_utf8_lossy(&out.stdout)
                .to_lowercase()
                .contains(&format!("\"{}\"", image.to_lowercase())),
            Err(_) => false,
        }
    }

    fn process_start(&self, exe: &Path, args: &[String], env: &[(String, String)]) -> Result<()> {
        let mut c = Command::new(exe);
        c.args(args).creation_flags(DETACHED_PROCESS);
        for (k, v) in env {
            c.env(k, v);
        }
        if let Some(dir) = exe.parent() {
            c.current_dir(dir);
        }
        c.spawn().with_context(|| format!("Impossible de lancer {}", exe.display()))?;
        Ok(())
    }

    fn process_stop(&self, image: &str) -> Result<()> {
        if !self.process_running(image) {
            return Ok(());
        }
        run(hidden("taskkill").args(["/F", "/IM", image]), "taskkill").map(|_| ())
    }

    fn broadcast_settings_change(&self) {
        let topics = ["ImmersiveColorSet", "WindowsThemeElement", "Policy"];
        unsafe {
            for t in topics {
                let w = wide(t);
                let mut res: usize = 0;
                SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, w.as_ptr() as isize, SMTO_ABORTIFHUNG, 800, &mut res);
            }
            let mut res: usize = 0;
            SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, 0, SMTO_ABORTIFHUNG, 800, &mut res);
        }
    }

    fn restart_explorer(&self) -> Result<()> {
        // Windows ne relance l'Explorateur tout seul (AutoRestartShell) que de façon
        // aléatoire après un taskkill /F. On attend un peu, puis on le relance nous-mêmes,
        // avec les droits de l'utilisateur (tâche planifiée « LIMITED ») plutôt qu'en admin.
        let _ = hidden("taskkill").args(["/F", "/IM", "explorer.exe"]).output();
        let wait = |secs: u64| {
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(secs) {
                if self.process_running("explorer.exe") {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(400));
            }
            false
        };
        std::thread::sleep(Duration::from_millis(800));
        if wait(3) {
            return Ok(());
        }
        let task = "RegieRelanceExplorateur";
        let created = hidden("schtasks")
            .args(["/Create", "/TN", task, "/TR", "explorer.exe", "/SC", "ONCE", "/ST", "00:00", "/RL", "LIMITED", "/IT", "/F"])
            .output()
            .map_or(false, |o| o.status.success());
        if created {
            let _ = hidden("schtasks").args(["/Run", "/TN", task]).output();
            let ok = wait(6);
            let _ = hidden("schtasks").args(["/Delete", "/TN", task, "/F"]).output();
            if ok {
                return Ok(());
            }
        }
        // Dernier recours : lancement direct (hérite des droits de Régie).
        let _ = Command::new("explorer.exe").creation_flags(DETACHED_PROCESS).spawn();
        if wait(6) {
            return Ok(());
        }
        Err(anyhow!("L'Explorateur ne s'est pas relancé : Ctrl+Maj+Échap, Exécuter une nouvelle tâche, explorer.exe"))
    }

    fn is_elevated(&self) -> bool {
        unsafe { IsUserAnAdmin() != 0 }
    }

    fn data_dir(&self) -> PathBuf {
        self.data_dir.clone()
    }

    fn create_restore_point(&self, description: &str) -> Result<()> {
        let safe: String = description.chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect();
        let script = format!("Checkpoint-Computer -Description '{safe}' -RestorePointType 'MODIFY_SETTINGS' -ErrorAction Stop");
        run(hidden("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script]), "la création du point de restauration")
            .map(|_| ())
    }

    fn set_autostart(&self, exe: Option<&Path>) -> Result<()> {
        match exe {
            Some(exe) => {
                let tr = format!("\"{}\" --background", exe.display());
                run(
                    hidden("schtasks").args(["/Create", "/TN", "Regie", "/TR", &tr, "/SC", "ONLOGON", "/RL", "HIGHEST", "/F"]),
                    "l'ajout au démarrage",
                )
                .map(|_| ())
            }
            None => {
                let _ = hidden("schtasks").args(["/Delete", "/TN", "Regie", "/F"]).output();
                Ok(())
            }
        }
    }
}
