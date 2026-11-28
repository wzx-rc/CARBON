fn main() {
    // Régie modifie des réglages machine (gestionnaire des tâches, Widgets, télémétrie) :
    // elle demande les droits administrateur au lancement.
    let windows = tauri_build::WindowsAttributes::new().app_manifest(include_str!("regie.manifest"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("échec de la préparation du build Tauri");
}
