use regie_core::*;
use std::path::PathBuf;

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

fn tmpdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("regie-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn engine(name: &str) -> (Engine, PathBuf) {
    let dir = tmpdir(name);
    let sim = SimPlatform::new(dir.clone());
    // Windows d'origine en mode clair.
    sim.seed_reg(Hive::CurrentUser, PERSONALIZE, "AppsUseLightTheme", RawValue::dword(1));
    (Engine::open(Box::new(sim)).unwrap(), dir)
}

fn read(e: &Engine, path: &str, name: &str) -> Option<RawValue> {
    e.platform().reg_read(Hive::CurrentUser, path, name).unwrap()
}

#[test]
fn master_on_then_off_restores_windows() {
    let (mut e, _) = engine("master");
    let before_wall = e.platform().wallpaper_get().unwrap();
    let r = e.set_master(true);
    assert!(!r.has_errors(), "{:?}", r.notes);
    assert!(e.state.applied.contains_key("appearance"));
    assert_eq!(read(&e, PERSONALIZE, "AppsUseLightTheme"), Some(RawValue::dword(0)));
    assert_ne!(e.platform().wallpaper_get().unwrap(), before_wall);

    let r = e.set_master(false);
    assert!(!r.has_errors(), "{:?}", r.notes);
    // La valeur qui existait revient, celle qui n'existait pas disparaît.
    assert_eq!(read(&e, PERSONALIZE, "AppsUseLightTheme"), Some(RawValue::dword(1)));
    assert_eq!(read(&e, PERSONALIZE, "SystemUsesLightTheme"), None);
    assert_eq!(e.platform().wallpaper_get().unwrap(), before_wall);
    assert!(e.state.applied.is_empty());
    // Les préférences sont gardées.
    assert_eq!(e.state.enabled.get("appearance"), Some(&true));
}

#[test]
fn changing_accent_keeps_the_first_original() {
    let (mut e, _) = engine("accent");
    e.set_master(true);
    e.set_accent("#8FC7FF");
    e.set_palette(Palette::WhiteMatte);
    assert_eq!(read(&e, PERSONALIZE, "AppsUseLightTheme"), Some(RawValue::dword(1)));
    e.set_master(false);
    assert_eq!(read(&e, PERSONALIZE, "AppsUseLightTheme"), Some(RawValue::dword(1)));
    assert_eq!(read(&e, r"Software\Microsoft\Windows\DWM", "AccentColor"), None);
}

#[test]
fn unwired_and_unconfigured_modules_are_blocked_not_fatal() {
    let (mut e, _) = engine("blocked");
    e.set_module("bar", true);
    e.set_module("dock", true);
    let r = e.set_master(true);
    assert!(!e.state.applied.contains_key("bar"));
    assert!(!e.state.applied.contains_key("dock"));
    assert!(r.notes.iter().any(|n| n.text.contains("Barre du haut")));
    let v = e.view();
    assert!(v.modules.iter().find(|m| m.id == "dock").unwrap().blocked.is_some());
}

#[test]
fn process_module_starts_and_stops() {
    let (mut e, dir) = engine("process");
    let exe = dir.join("yasb.exe");
    std::fs::write(&exe, b"").unwrap();
    e.set_source("bar", exe.to_str().unwrap());
    e.set_module("bar", true);
    e.set_master(true);
    assert!(e.platform().process_running("yasb.exe"));
    e.set_module("bar", false);
    assert!(!e.platform().process_running("yasb.exe"));
}

#[test]
fn state_survives_reopen_and_panic_reverts() {
    let (mut e, dir) = engine("reopen");
    e.set_master(true);
    let applied = e.state.applied.len();
    drop(e);
    let sim = SimPlatform::new(dir.clone());
    let mut e2 = Engine::open(Box::new(sim)).unwrap();
    assert_eq!(e2.state.applied.len(), applied);
    assert!(e2.state.master);
    let r = e2.panic();
    assert!(!e2.state.master);
    assert!(e2.state.applied.is_empty(), "{:?}", r.notes);
}

#[test]
fn boot_guard_trips_after_two_unstable_starts() {
    let (mut e, _) = engine("guard");
    e.set_master(true);
    assert!(e.boot_guard().is_none());
    assert!(e.boot_guard().is_none());
    let tripped = e.boot_guard();
    assert!(tripped.is_some());
    assert!(!e.state.master);
    assert!(e.state.applied.is_empty());
    e.mark_stable();
    assert_eq!(e.state.unclean_starts, 0);
}

#[test]
fn explorer_restart_only_when_needed() {
    let dir = tmpdir("explorer");
    let sim = SimPlatform::new(dir);
    let mut e = Engine::open(Box::new(sim)).unwrap();
    for id in ["widgets", "copilot", "search", "telemetry"] {
        e.set_module(id, false);
    }
    let r = e.set_master(true);
    assert!(!r.notes.iter().any(|n| n.text.contains("Explorateur relancé")));
    let r = e.set_module("copilot", true);
    assert!(r.notes.iter().any(|n| n.text.contains("Explorateur relancé")), "{:?}", r.notes);
}

#[test]
fn wallpaper_bmp_is_valid() {
    let bmp = regie_core::wallpaper::render_bmp(Palette::Carbone, 64, 36);
    assert_eq!(&bmp[0..2], b"BM");
    assert_eq!(bmp.len(), 54 + 64 * 3 * 36);
}

#[test]
fn accent_shades_center_on_base() {
    let s = regie_core::catalog::accent_shades(100, 150, 200);
    assert_eq!(s[3], (100, 150, 200));
    assert!(s[0].0 > s[3].0 && s[7].0 < s[3].0);
}

#[test]
fn windhawk_dock_applies_and_restores_user_styles() {
    let dir = tmpdir("windhawk");
    let wh = dir.join("Windhawk");
    std::fs::create_dir_all(&wh).unwrap();
    // windhawk.ini en UTF-16, comme l'écrit Windows.
    let ini = "[Storage]\r\nRegistryKey=HKEY_LOCAL_MACHINE\\SOFTWARE\\Windhawk\r\nPortable=0\r\n";
    let mut bytes = vec![0xFF, 0xFE];
    for u in ini.encode_utf16() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    std::fs::write(wh.join("windhawk.ini"), bytes).unwrap();

    let sim = SimPlatform::new(dir.clone());
    let cfg = r"SOFTWARE\Windhawk\Engine\Mods\windows-11-taskbar-styler";
    let set = r"SOFTWARE\Windhawk\Engine\Mods\windows-11-taskbar-styler\Settings";
    sim.seed_reg(Hive::LocalMachine, cfg, "LibraryFileName", RawValue::sz("x.dll"));
    sim.seed_reg(Hive::LocalMachine, cfg, "Disabled", RawValue::dword(1));
    sim.seed_reg(Hive::LocalMachine, set, "theme", RawValue::sz("WinXP"));
    sim.seed_reg(Hive::LocalMachine, set, "controlStyles[5].target", RawValue::sz("Old"));
    let mut e = Engine::open(Box::new(sim)).unwrap();
    e.set_source("windhawk", wh.to_str().unwrap());
    let r = e.set_master(true);
    assert!(e.state.applied.contains_key("dock"), "{:?}", r.notes);
    let rd = |e: &Engine, p: &str, n: &str| e.platform().reg_read(Hive::LocalMachine, p, n).unwrap();
    assert_eq!(rd(&e, set, "theme"), Some(RawValue::sz("DockLike")));
    assert_eq!(rd(&e, cfg, "Disabled"), Some(RawValue::dword(0)));
    assert_eq!(rd(&e, set, "controlStyles[5].target"), None);
    assert!(rd(&e, cfg, "SettingsChangeTime").is_some());

    e.set_master(false);
    assert_eq!(rd(&e, set, "theme"), Some(RawValue::sz("WinXP")));
    assert_eq!(rd(&e, cfg, "Disabled"), Some(RawValue::dword(1)));
    assert_eq!(rd(&e, set, "controlStyles[5].target"), Some(RawValue::sz("Old")));
    assert_eq!(rd(&e, cfg, "SettingsChangeTime"), None);
}

#[test]
fn windhawk_missing_mod_is_reported() {
    let dir = tmpdir("windhawk-missing");
    let wh = dir.join("Windhawk");
    std::fs::create_dir_all(&wh).unwrap();
    std::fs::write(wh.join("windhawk.ini"), "[Storage]\nRegistryKey=HKLM\\SOFTWARE\\Windhawk\n").unwrap();
    let mut e = Engine::open(Box::new(SimPlatform::new(dir))).unwrap();
    e.set_source("windhawk", wh.to_str().unwrap());
    let v = e.view();
    let start = v.modules.iter().find(|m| m.id == "start").unwrap();
    assert!(start.blocked.as_deref().unwrap().contains("Start Menu Styler"));
}

#[test]
fn yasb_gets_its_own_carbone_config_and_cleans_up() {
    let (mut e, dir) = engine("yasb");
    let exe = dir.join("yasb.exe");
    std::fs::write(&exe, b"").unwrap();
    e.set_source("bar", exe.to_str().unwrap());
    e.set_master(true);
    let css = dir.join("yasb").join("styles.css");
    assert!(css.exists());
    assert!(std::fs::read_to_string(&css).unwrap().contains("#121013"));
    e.set_palette(Palette::WhiteMatte);
    assert!(std::fs::read_to_string(&css).unwrap().contains("#F3F3F5"));
    e.set_master(false);
    assert!(!css.exists());
    assert!(!e.platform().process_running("yasb.exe"));
}

#[test]
fn journal_records_commands_details_and_errors() {
    let (mut e, dir) = engine("journal");
    e.set_master(true);
    let r = e.set_accent("pas-une-couleur");
    assert!(r.has_errors());
    let text = std::fs::read_to_string(dir.join("journal.log")).unwrap();
    assert!(text.contains("Ouverture du moteur"), "{text}");
    assert!(text.contains("[cmd] Interrupteur principal ON"), "{text}");
    assert!(text.contains(" : appliqué"), "{text}");
    assert!(text.contains("[cmd] Accent pas-une-couleur : ÉCHEC"), "{text}");
    assert!(text.contains("[erreur]   Couleur invalide : pas-une-couleur"), "{text}");
    // Chaque ligne commence par un horodatage UTC.
    let first = text.lines().next().unwrap();
    assert_eq!(&first[4..5], "-");
    assert_eq!(&first[19..21], "Z ");
    let tail = e.journal().tail(2);
    assert_eq!(tail.len(), 2);
    assert!(tail[1].contains("Couleur invalide"));
    assert_eq!(e.view().journal_path, dir.join("journal.log").display().to_string());
}

#[test]
fn journal_rotates_past_one_megabyte() {
    let dir = tmpdir("journal-rotate");
    let j = Journal::new(&dir);
    std::fs::write(dir.join("journal.log"), vec![b'x'; 1024 * 1024 + 1]).unwrap();
    j.line("info", "après rotation");
    assert!(dir.join("journal.1.log").exists());
    assert!(std::fs::read_to_string(dir.join("journal.log")).unwrap().contains("après rotation"));
}
