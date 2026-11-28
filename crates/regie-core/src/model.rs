use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Ruche du registre ciblée.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hive {
    CurrentUser,
    LocalMachine,
}

impl Hive {
    pub fn short(&self) -> &'static str {
        match self {
            Hive::CurrentUser => "HKCU",
            Hive::LocalMachine => "HKLM",
        }
    }
}

/// Valeur brute de registre : type Windows (REG_SZ = 1, REG_DWORD = 4…) + octets.
/// On garde les octets tels quels pour restaurer exactement l'original.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawValue {
    pub kind: u32,
    pub bytes: Vec<u8>,
}

pub const REG_SZ: u32 = 1;
pub const REG_BINARY: u32 = 3;
pub const REG_DWORD: u32 = 4;

impl RawValue {
    pub fn dword(v: u32) -> Self {
        RawValue { kind: REG_DWORD, bytes: v.to_le_bytes().to_vec() }
    }
    pub fn sz(s: &str) -> Self {
        let mut bytes = Vec::with_capacity((s.len() + 1) * 2);
        for u in s.encode_utf16().chain(std::iter::once(0)) {
            bytes.extend_from_slice(&u.to_le_bytes());
        }
        RawValue { kind: REG_SZ, bytes }
    }
    pub fn binary(b: Vec<u8>) -> Self {
        RawValue { kind: REG_BINARY, bytes: b }
    }
}

/// Ce qu'un module demande de faire.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Reg { hive: Hive, path: String, name: String, value: RawValue },
    /// Retire une valeur (gardée de côté pour le retour arrière).
    RegDelete { hive: Hive, path: String, name: String },
    Wallpaper { path: PathBuf },
    Process { exe: PathBuf, args: Vec<String>, env: Vec<(String, String)> },
    /// Fichier qui appartient à Régie (dans son dossier) : écrit à l'application, supprimé au retrait.
    OwnedFile { path: PathBuf, contents: Vec<u8> },
}

impl Action {
    /// Clé unique de la cible, pour ne capturer l'original qu'une seule fois.
    pub fn target(&self) -> String {
        match self {
            Action::Reg { hive, path, name, .. } | Action::RegDelete { hive, path, name } => reg_target(*hive, path, name),
            Action::Wallpaper { .. } => "wallpaper".into(),
            Action::Process { exe, .. } => format!("process:{}", image_name(exe)),
            Action::OwnedFile { path, .. } => format!("file:{}", path.display().to_string().to_lowercase()),
        }
    }
}

/// L'état d'origine capturé avant une action.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Original {
    Reg { hive: Hive, path: String, name: String, prev: Option<RawValue> },
    Wallpaper { prev: String },
    Process { image: String, was_running: bool },
    Owned { path: String },
}

impl Original {
    pub fn target(&self) -> String {
        match self {
            Original::Reg { hive, path, name, .. } => reg_target(*hive, path, name),
            Original::Wallpaper { .. } => "wallpaper".into(),
            Original::Process { image, .. } => format!("process:{}", image.to_lowercase()),
            Original::Owned { path } => format!("file:{}", path.to_lowercase()),
        }
    }
}

fn reg_target(hive: Hive, path: &str, name: &str) -> String {
    format!("{}\\{}\\{}", hive.short(), path.to_lowercase(), name.to_lowercase())
}

pub fn image_name(exe: &std::path::Path) -> String {
    exe.file_name().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Palette {
    #[default]
    Carbone,
    DarkMatte,
    WhiteMatte,
}

impl Palette {
    pub fn is_light(&self) -> bool {
        matches!(self, Palette::WhiteMatte)
    }
    pub fn slug(&self) -> &'static str {
        match self {
            Palette::Carbone => "carbone",
            Palette::DarkMatte => "dark-matte",
            Palette::WhiteMatte => "white-matte",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub palette: Palette,
    /// Couleur d'accent en hexadécimal, "#RRGGBB".
    pub accent: String,
    /// Chemins des exécutables externes : "bar", "pulsar", "taskmgr".
    pub sources: BTreeMap<String, String>,
    pub autostart: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            palette: Palette::Carbone,
            accent: "#E9E6EC".into(),
            sources: BTreeMap::new(),
            autostart: false,
        }
    }
}

/// Tout ce que Régie garde sur disque.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub version: u32,
    pub master: bool,
    /// Préférence de l'utilisateur pour chaque module (gardée même master coupé).
    pub enabled: BTreeMap<String, bool>,
    pub settings: Settings,
    /// Originaux capturés, par module actuellement appliqué.
    pub applied: BTreeMap<String, Vec<Original>>,
    /// Démarrages qui ne sont pas arrivés jusqu'à « stable ».
    pub unclean_starts: u32,
}

impl Default for State {
    fn default() -> Self {
        State {
            version: 1,
            master: false,
            enabled: BTreeMap::new(),
            settings: Settings::default(),
            applied: BTreeMap::new(),
            unclean_starts: 0,
        }
    }
}

/// "#RRGGBB" -> (r, g, b). Renvoie None si le format est invalide.
pub fn parse_hex(hex: &str) -> Option<(u8, u8, u8)> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let n = u32::from_str_radix(h, 16).ok()?;
    Some(((n >> 16) as u8, (n >> 8) as u8, n as u8))
}
