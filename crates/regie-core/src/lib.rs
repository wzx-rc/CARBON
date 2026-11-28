//! Cœur de Régie : un moteur qui applique et retire des modules de thème
//! en sauvegardant toujours l'état d'origine de Windows avant d'y toucher.
//!
//! Principe : un module se décrit par une liste d'actions (valeur de registre,
//! fond d'écran, processus). Avant chaque action, le moteur capture la valeur
//! d'origine et l'écrit sur disque. Retirer un module rejoue ces captures à
//! l'envers. L'interrupteur maître retire tout, sans perdre les préférences.

pub mod catalog;
pub mod engine;
pub mod journal;
pub mod model;
pub mod platform;
pub mod wallpaper;
pub mod windhawk;

pub use catalog::{catalog, Group, Impact, ModuleDef};
pub use journal::Journal;
pub use engine::{Engine, ModuleView, Note, NoteLevel, Report, View};
pub use model::{Action, Hive, Original, Palette, RawValue, Settings, State};
pub use platform::{default_platform, Platform, SimPlatform};
