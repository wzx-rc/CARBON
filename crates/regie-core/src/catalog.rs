//! Le catalogue des modules du thème et les actions de chacun.

use crate::model::{parse_hex, Action, Hive, RawValue, Settings};
use crate::platform::Platform;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    Apparence,
    Interface,
    Fenetres,
    Allegement,
}

/// Ce qu'il faut pour que le changement se voie ou disparaisse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Impact {
    /// Immédiat.
    Hot,
    /// Redémarrage automatique de l'Explorateur (quelques secondes).
    Explorer,
    /// Redémarrage de Windows.
    Reboot,
}

#[derive(Clone, Debug, Serialize)]
pub struct ModuleDef {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub group: Group,
    pub icon: &'static str,
    pub impact: Impact,
    pub needs_admin: bool,
    /// false : affiché dans Régie mais pas encore branché.
    pub wired: bool,
    pub default_on: bool,
}

const fn m(
    id: &'static str,
    name: &'static str,
    desc: &'static str,
    group: Group,
    icon: &'static str,
    impact: Impact,
    needs_admin: bool,
    wired: bool,
    default_on: bool,
) -> ModuleDef {
    ModuleDef { id, name, desc, group, icon, impact, needs_admin, wired, default_on }
}

static CATALOG: &[ModuleDef] = &[
    m("appearance", "Mode sombre et accent", "Palette et couleur d'accent de Windows", Group::Apparence, "drop", Impact::Hot, false, true, true),
    m("wallpaper", "Fond Carbone", "Fond d'écran généré pour la palette", Group::Apparence, "screen", Impact::Hot, false, true, true),
    m("bar", "Barre du haut", "Menu, Git, réseau, horloge", Group::Interface, "bar", Impact::Hot, false, true, true),
    m("ile", "Île et cadrans", "Pulsar : Claude Code, volume, luminosité", Group::Interface, "ile", Impact::Hot, false, true, true),
    m("dock", "Dock", "Barre des tâches flottante en graphite (Windhawk)", Group::Interface, "dock", Impact::Hot, true, true, true),
    m("start", "Menu Démarrer", "Carbone, sans section Recommandé (Windhawk)", Group::Fenetres, "start", Impact::Hot, true, true, true),
    m("explorer", "Explorateur", "Fonds et volets en Carbone (Windhawk)", Group::Fenetres, "folder", Impact::Hot, true, true, true),
    m("taskmgr", "Gestionnaire des tâches", "Remplace taskmgr.exe, Ctrl+Maj+Échap compris", Group::Fenetres, "pulse", Impact::Hot, true, true, false),
    m("icons", "Icônes système", "Dossiers et icônes en graphite", Group::Fenetres, "image", Impact::Reboot, true, false, false),
    m("widgets", "Widgets", "Protégé par Windows 11 : à couper dans Paramètres, Personnalisation, Barre des tâches", Group::Allegement, "widgets", Impact::Explorer, false, false, false),
    m("copilot", "Copilot", "Retiré de la barre et du système", Group::Allegement, "spark", Impact::Explorer, false, true, true),
    m("search", "Recherche web", "Démarrer ne cherche plus sur Bing", Group::Allegement, "search", Impact::Explorer, false, true, true),
    m("telemetry", "Télémétrie", "Collecte de données réduite au minimum", Group::Allegement, "signal", Impact::Hot, true, true, false),
];

pub fn catalog() -> &'static [ModuleDef] {
    CATALOG
}

pub fn find(id: &str) -> Option<&'static ModuleDef> {
    CATALOG.iter().find(|d| d.id == id)
}

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const ACCENT: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
const DWM: &str = r"Software\Microsoft\Windows\DWM";
const DESKTOP: &str = r"Control Panel\Desktop";
const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const IFEO_TASKMGR: &str =
    r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe";

fn reg(hive: Hive, path: &str, name: &str, value: RawValue) -> Action {
    Action::Reg { hive, path: path.into(), name: name.into(), value }
}

/// Chemin d'un exécutable externe configuré, s'il existe.
fn source(settings: &Settings, key: &str, label: &str) -> Result<PathBuf, String> {
    match settings.sources.get(key).map(|s| s.trim()).filter(|s| !s.is_empty()) {
        None => Err(format!("Indique le chemin de {label} dans Sources.")),
        Some(p) => {
            let path = PathBuf::from(p);
            if path.is_file() {
                Ok(path)
            } else {
                Err(format!("{label} introuvable : {p}"))
            }
        }
    }
}

/// Les actions d'un module, ou la raison pour laquelle il ne peut pas s'appliquer.
pub fn actions(id: &str, settings: &Settings, data_dir: &Path, platform: &dyn Platform) -> Result<Vec<Action>, String> {
    let def = find(id).ok_or_else(|| format!("Module inconnu : {id}"))?;
    if !def.wired {
        if id == "widgets" {
            return Err("Windows 11 protège ce réglage : coupe Widgets dans Paramètres, Personnalisation, Barre des tâches.".into());
        }
        return Err("Pas encore branché : arrive dans une prochaine version.".into());
    }
    use Hive::*;
    Ok(match id {
        "appearance" => appearance_actions(settings),
        "dock" | "start" | "explorer" => crate::windhawk::actions(id, settings, platform)?,
        "wallpaper" => vec![
            reg(CurrentUser, DESKTOP, "WallpaperStyle", RawValue::sz("10")),
            reg(CurrentUser, DESKTOP, "TileWallpaper", RawValue::sz("0")),
            Action::Wallpaper { path: crate::wallpaper::file_for(data_dir, settings.palette) },
        ],
        "bar" => bar_actions(source(settings, "bar", "la barre (YASB, Zebar…)")?, settings, data_dir),
        "ile" => {
            // La palette Carbone de Pulsar (extras/pulsar-carbone) se lit dans ces variables.
            let theme = if settings.palette == crate::model::Palette::Carbone { "carbone" } else { "dark-matte" };
            let env = vec![("PULSAR_THEME".into(), theme.into()), ("PULSAR_ACCENT".into(), settings.accent.clone())];
            vec![Action::Process { exe: source(settings, "pulsar", "Pulsar pour Windows")?, args: vec![], env }]
        }
        "taskmgr" => {
            let exe = source(settings, "taskmgr", "ton gestionnaire des tâches")?;
            vec![reg(LocalMachine, IFEO_TASKMGR, "Debugger", RawValue::sz(&format!("\"{}\"", exe.display())))]
        }
        // La stratégie HKLM\SOFTWARE\Policies\Microsoft\Dsh est refusée (accès refusé) sur certains
        // Windows 11 récents, même en admin : on masque le bouton Widgets côté utilisateur.
        "widgets" => vec![reg(CurrentUser, ADVANCED, "TaskbarDa", RawValue::dword(0))],
        "copilot" => vec![
            reg(CurrentUser, ADVANCED, "ShowCopilotButton", RawValue::dword(0)),
            reg(CurrentUser, r"Software\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot", RawValue::dword(1)),
        ],
        "search" => vec![reg(CurrentUser, r"Software\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions", RawValue::dword(1))],
        "telemetry" => vec![reg(LocalMachine, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", RawValue::dword(0))],
        other => return Err(format!("Module sans actions : {other}")),
    })
}

/// La barre : si c'est YASB, Régie lui fournit sa configuration Carbone dans son
/// propre dossier (YASB_CONFIG_HOME). La configuration de l'utilisateur n'est pas touchée.
fn bar_actions(exe: PathBuf, settings: &Settings, data_dir: &Path) -> Vec<Action> {
    let is_yasb = crate::model::image_name(&exe).contains("yasb");
    if !is_yasb {
        return vec![Action::Process { exe, args: vec![], env: vec![] }];
    }
    let dir = data_dir.join("yasb");
    vec![
        Action::OwnedFile { path: dir.join("config.yaml"), contents: YASB_CONFIG.as_bytes().to_vec() },
        Action::OwnedFile { path: dir.join("styles.css"), contents: yasb_styles(settings.palette).into_bytes() },
        Action::Process { exe, args: vec![], env: vec![("YASB_CONFIG_HOME".into(), dir.display().to_string())] },
    ]
}

const YASB_CONFIG: &str = include_str!("../assets/yasb/config.yaml");
const YASB_STYLES: &str = include_str!("../assets/yasb/styles.css");

pub fn yasb_styles(p: crate::model::Palette) -> String {
    use crate::model::Palette::*;
    let (name, bg, surface, line, hover, ink, ink2) = match p {
        Carbone => ("Carbone", "#121013", "#1C191D", "rgba(255, 255, 255, 0.07)", "rgba(255, 255, 255, 0.06)", "#EEEBF0", "rgba(238, 235, 240, 0.62)"),
        DarkMatte => ("Dark Matte", "#0E0F14", "#161925", "rgba(200, 215, 255, 0.10)", "rgba(200, 215, 255, 0.07)", "#F5EFE8", "rgba(245, 239, 232, 0.62)"),
        WhiteMatte => ("White Matte", "#F3F3F5", "#FFFFFF", "rgba(0, 0, 0, 0.08)", "rgba(0, 0, 0, 0.05)", "#1B1A1D", "rgba(27, 26, 29, 0.62)"),
    };
    YASB_STYLES
        .replace("{{PALETTE}}", name)
        .replace("{{BG}}", bg)
        .replace("{{SURFACE}}", surface)
        .replace("{{LINE}}", line)
        .replace("{{HOVER}}", hover)
        .replace("{{INK2}}", ink2)
        .replace("{{INK}}", ink)
}

fn appearance_actions(settings: &Settings) -> Vec<Action> {
    use Hive::CurrentUser as U;
    let light = if settings.palette.is_light() { 1 } else { 0 };
    let (r, g, b) = parse_hex(&settings.accent).unwrap_or((0xE9, 0xE6, 0xEC));
    let shades = accent_shades(r, g, b);
    let abgr = |(r, g, b): (u8, u8, u8)| 0xFF00_0000 | ((b as u32) << 16) | ((g as u32) << 8) | r as u32;
    let argb = |(r, g, b): (u8, u8, u8), a: u32| (a << 24) | ((r as u32) << 16) | ((g as u32) << 8) | b as u32;
    let mut palette = Vec::with_capacity(32);
    for (r, g, b) in shades {
        palette.extend_from_slice(&[r, g, b, 0]);
    }
    vec![
        reg(U, PERSONALIZE, "AppsUseLightTheme", RawValue::dword(light)),
        reg(U, PERSONALIZE, "SystemUsesLightTheme", RawValue::dword(light)),
        reg(U, PERSONALIZE, "ColorPrevalence", RawValue::dword(0)),
        reg(U, DESKTOP, "AutoColorization", RawValue::dword(0)),
        reg(U, ACCENT, "AccentPalette", RawValue::binary(palette)),
        reg(U, ACCENT, "AccentColorMenu", RawValue::dword(abgr(shades[3]))),
        reg(U, ACCENT, "StartColorMenu", RawValue::dword(abgr(shades[5]))),
        reg(U, DWM, "AccentColor", RawValue::dword(abgr(shades[3]))),
        reg(U, DWM, "ColorizationColor", RawValue::dword(argb(shades[3], 0xC4))),
        reg(U, DWM, "ColorizationAfterglow", RawValue::dword(argb(shades[3], 0xC4))),
        reg(U, DWM, "ColorPrevalence", RawValue::dword(0)),
    ]
}

/// Les 8 nuances que Windows attend dans AccentPalette : 3 claires, la base, 3 sombres, une très sombre.
pub fn accent_shades(r: u8, g: u8, b: u8) -> [(u8, u8, u8); 8] {
    let mix = |c: u8, target: f32, t: f32| ((c as f32) + (target - c as f32) * t).round().clamp(0.0, 255.0) as u8;
    let tint = |t: f32| (mix(r, 255.0, t), mix(g, 255.0, t), mix(b, 255.0, t));
    let shade = |t: f32| (mix(r, 0.0, t), mix(g, 0.0, t), mix(b, 0.0, t));
    [tint(0.6), tint(0.4), tint(0.2), (r, g, b), shade(0.2), shade(0.4), shade(0.6), shade(0.8)]
}

pub fn group_label(g: Group) -> &'static str {
    match g {
        Group::Apparence => "Apparence",
        Group::Interface => "Interface",
        Group::Fenetres => "Fenêtres",
        Group::Allegement => "Allègement",
    }
}
