//! Pilotage de Windhawk : dock (Taskbar Styler), menu Démarrer (Start Menu
//! Styler) et Explorateur (File Explorer Styler).
//!
//! Windhawk range la configuration de chaque mod dans le registre, sous la clé
//! indiquée par `RegistryKey` dans `windhawk.ini` (section `[Storage]`) :
//!   <racine>\Engine\Mods\<mod>             Disabled, SettingsChangeTime
//!   <racine>\Engine\Mods\<mod>\Settings    theme, controlStyles[0].target…
//! Le moteur de Windhawk surveille ces clés et recharge un mod dès que
//! `SettingsChangeTime` change. Régie écrit ses styles Carbone à cet endroit,
//! en capturant chaque valeur d'origine comme pour tout autre module.

use crate::model::{Action, Hive, Palette, RawValue, Settings};
use crate::platform::Platform;
use std::path::{Path, PathBuf};

pub const DEFAULT_INSTALL: &str = r"C:\Program Files\Windhawk";

pub struct ModSpec {
    pub id: &'static str,
    pub label: &'static str,
}

pub fn spec(module: &str) -> Option<ModSpec> {
    Some(match module {
        "dock" => ModSpec { id: "windows-11-taskbar-styler", label: "Windows 11 Taskbar Styler" },
        "start" => ModSpec { id: "windows-11-start-menu-styler", label: "Windows 11 Start Menu Styler" },
        "explorer" => ModSpec { id: "windows-11-file-explorer-styler", label: "Windows 11 File Explorer Styler" },
        _ => return None,
    })
}

/// La racine de configuration de Windhawk : ruche + sous-clé.
pub fn storage_root(settings: &Settings) -> Result<(Hive, String), String> {
    let folder = settings
        .sources
        .get("windhawk")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_INSTALL.to_string());
    let ini = PathBuf::from(&folder).join("windhawk.ini");
    let text = read_ini_text(&ini).ok_or_else(|| {
        format!("Windhawk introuvable dans {folder}. Installe Windhawk ou indique son dossier dans Sources.")
    })?;
    let section = ini_section(&text, "Storage");
    if section.iter().any(|(k, v)| k.eq_ignore_ascii_case("Portable") && v.trim() == "1") {
        return Err("Windhawk est en version portable : Régie ne sait piloter que la version installée.".into());
    }
    let key = section
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("RegistryKey"))
        .map(|(_, v)| v.trim().to_string())
        .unwrap_or_else(|| r"HKEY_LOCAL_MACHINE\SOFTWARE\Windhawk".into());
    parse_registry_key(&key).ok_or_else(|| format!("Clé de registre Windhawk non prise en charge : {key}"))
}

pub fn parse_registry_key(key: &str) -> Option<(Hive, String)> {
    let (base, rest) = key.split_once('\\')?;
    let hive = match base.to_ascii_uppercase().as_str() {
        "HKEY_LOCAL_MACHINE" | "HKLM" => Hive::LocalMachine,
        "HKEY_CURRENT_USER" | "HKCU" => Hive::CurrentUser,
        _ => return None,
    };
    Some((hive, rest.trim_end_matches('\\').to_string()))
}

/// Les .ini Win32 peuvent être en UTF-16 (avec BOM) ou en UTF-8/ANSI.
fn read_ini_text(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(String::from_utf16_lossy(&units))
    } else {
        let b = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
        Some(String::from_utf8_lossy(b).into_owned())
    }
}

pub fn ini_section(text: &str, name: &str) -> Vec<(String, String)> {
    let mut inside = false;
    let mut out = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') && l.ends_with(']') {
            inside = l[1..l.len() - 1].trim().eq_ignore_ascii_case(name);
            continue;
        }
        if inside && !l.starts_with(';') {
            if let Some((k, v)) = l.split_once('=') {
                out.push((k.trim().to_string(), v.trim().to_string()));
            }
        }
    }
    out
}

/// Couleurs Carbone selon la palette : fond, surface, bordure.
fn colors(p: Palette) -> (&'static str, &'static str, &'static str) {
    match p {
        Palette::Carbone => ("#F2121013", "#FF1C191D", "#1AFFFFFF"),
        Palette::DarkMatte => ("#F20E0F14", "#FF161925", "#1AFFFFFF"),
        Palette::WhiteMatte => ("#F2F3F3F5", "#FFFFFFFF", "#14000000"),
    }
}

/// Les réglages Windhawk que Régie écrit pour un module.
pub struct ModSettings {
    pub theme: &'static str,
    pub values: Vec<(String, String)>,
}

pub fn carbone_settings(module: &str, p: Palette) -> ModSettings {
    let (bg, surface, border) = colors(p);
    let mut values: Vec<(String, String)> = Vec::new();
    let mut style = |i: usize, target: &str, styles: &[String]| {
        values.push((format!("controlStyles[{i}].target"), target.to_string()));
        for (j, s) in styles.iter().enumerate() {
            values.push((format!("controlStyles[{i}].styles[{j}]"), s.clone()));
        }
    };
    let theme = match module {
        "dock" => {
            // Thème DockLike (barre flottante), fond graphite, sans liseré.
            style(0, "Rectangle#BackgroundStroke", &["Visibility=Collapsed".into()]);
            values.push(("styleConstants[0]".into(), format!("DockBackground=<SolidColorBrush Color=\"{bg}\" />")));
            "DockLike"
        }
        "start" => {
            style(0, "Border#AcrylicBorder", &[format!("Background={bg}"), format!("BorderBrush={border}"), "CornerRadius=12".into()]);
            style(1, "Border#AcrylicOverlay", &["Visibility=Collapsed".into()]);
            "NoRecommendedSection"
        }
        "explorer" => {
            values.push(("backgroundTranslucentEffect".into(), "none".into()));
            values.push(("themeResourceVariables[0]".into(), format!("SolidBackgroundFillColorBase=#FF{}", &bg[3..])));
            values.push(("themeResourceVariables[1]".into(), format!("LayerFillColorDefault=#FF{}", &surface[3..])));
            "Minimal Explorer11"
        }
        _ => "",
    };
    ModSettings { theme, values }
}

/// Les actions d'un module Windhawk, ou la raison pour laquelle il ne peut pas s'appliquer.
pub fn actions(module: &str, settings: &Settings, platform: &dyn Platform) -> Result<Vec<Action>, String> {
    let spec = spec(module).ok_or_else(|| format!("Pas un module Windhawk : {module}"))?;
    let (hive, root) = storage_root(settings)?;
    let config = format!(r"{root}\Engine\Mods\{}", spec.id);
    let installed = platform
        .reg_read(hive, &config, "LibraryFileName")
        .map_err(|e| format!("Lecture de la configuration Windhawk impossible : {e:#}"))?
        .is_some();
    if !installed {
        return Err(format!("Installe le mod « {} » dans Windhawk.", spec.label));
    }
    let settings_key = format!(r"{config}\Settings");
    let wanted = carbone_settings(module, settings.palette);
    let mut actions = vec![Action::Reg {
        hive,
        path: settings_key.clone(),
        name: "theme".into(),
        value: RawValue::sz(wanted.theme),
    }];
    for (name, value) in &wanted.values {
        actions.push(Action::Reg { hive, path: settings_key.clone(), name: name.clone(), value: RawValue::sz(value) });
    }
    // Les anciens styles de l'utilisateur se mélangeraient aux nôtres : on les
    // met de côté (et ils reviennent quand le module est coupé).
    let ours: Vec<String> = std::iter::once("theme".to_string()).chain(wanted.values.iter().map(|(n, _)| n.clone())).collect();
    let existing = platform.reg_list_values(hive, &settings_key).unwrap_or_default();
    for name in existing {
        if !ours.iter().any(|o| o.eq_ignore_ascii_case(&name)) {
            actions.push(Action::RegDelete { hive, path: settings_key.clone(), name });
        }
    }
    actions.push(Action::Reg { hive, path: config.clone(), name: "Disabled".into(), value: RawValue::dword(0) });
    // Toujours un nouvel horodatage : c'est ce qui fait recharger le mod.
    let previous = platform
        .reg_read(hive, &config, "SettingsChangeTime")
        .ok()
        .flatten()
        .and_then(|v| v.bytes.get(0..4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])));
    actions.push(Action::Reg { hive, path: config, name: "SettingsChangeTime".into(), value: RawValue::dword(change_time(previous)) });
    Ok(actions)
}

pub fn change_time(previous: Option<u32>) -> u32 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as u32 & 0x7fff_ffff)
        .unwrap_or(1);
    match previous {
        Some(p) if p >= now => (p.wrapping_add(1)) & 0x7fff_ffff,
        _ => now,
    }
}
