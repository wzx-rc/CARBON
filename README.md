# Régie

Le hub de contrôle du thème Windows Carbone. Une seule app pour activer, régler
et couper chaque élément du thème, avec un interrupteur maître qui ramène
Windows à son état d'origine.

## Ce que fait la version 0.1

| Module | État | Comment il se coupe |
| --- | --- | --- |
| Mode sombre et accent | Branché | À chaud |
| Fond Carbone (généré pour chaque palette) | Branché | À chaud |
| Barre du haut (YASB, Zebar…) | Branché, chemin à indiquer dans Sources. Avec YASB, Régie fournit sa propre configuration Carbone | À chaud |
| Île et cadrans (Pulsar pour Windows) | Branché, chemin à indiquer dans Sources. Palette Carbone : `Theme.cs` gardé hors du dépôt (dérivé de Pulsar, licence PolyForm Noncommercial) | À chaud |
| Gestionnaire des tâches (redirection de taskmgr.exe) | Branché, chemin à indiquer dans Sources | À chaud |
| Widgets, Copilot, recherche web | Branché | Relance l'Explorateur |
| Télémétrie | Branché | À chaud |
| Dock, Menu Démarrer, Explorateur (via Windhawk et ses mods Styler) | Branché, Windhawk et les mods à installer | À chaud |
| Icônes système | Prochaine version | Redémarrage |

## Windhawk

Régie écrit ses styles Carbone dans la configuration des mods Windhawk
(`<RegistryKey>\Engine\Mods\<mod>\Settings`, clé lue dans `windhawk.ini`), active
le mod et met à jour `SettingsChangeTime` pour que Windhawk recharge. Tes
anciens réglages de ces mods sont gardés de côté et reviennent quand le module
est coupé. Mods à installer dans Windhawk : Windows 11 Taskbar Styler, Windows
11 Start Menu Styler, Windows 11 File Explorer Styler.

## Les filets de sécurité

- **État d'origine sauvegardé** : avant de toucher à une valeur, Régie lit
  l'original et l'écrit sur disque (`%LOCALAPPDATA%\Regie\state.json`). Couper
  un module rejoue ces originaux à l'envers ; une valeur qui n'existait pas est
  supprimée.
- **Interrupteur maître** : retire tout, garde les préférences.
- **Coupure d'urgence** : `Ctrl+Alt+Maj+R`, même fenêtre fermée.
- **Sortie de secours** : `regie-restore.exe` (dossier `bin` de l'installation)
  remet Windows d'origine sans ouvrir l'interface. Journal dans
  `%LOCALAPPDATA%\Regie\restauration.log`.
- **Garde anti-plantage** : si deux lancements de suite n'atteignent pas trois
  minutes de fonctionnement, Régie coupe le thème au lancement suivant (avec
  « Lancer au démarrage » activé).
- **Point de restauration** Windows en un clic (section Sécurité).

## Organisation

```
crates/regie-core     le moteur : catalogue des modules, sauvegarde, application, retour arrière
crates/regie-restore  la sortie de secours en ligne de commande
src-tauri             l'app Tauri 2 (fenêtre, commandes, raccourci d'urgence)
ui                    l'interface (HTML, CSS, JS sans dépendance)
```

Le moteur tourne aussi hors Windows sur une plateforme simulée : c'est elle
que les tests utilisent (`cargo test -p regie-core`), et `ui/index.html`
s'ouvre dans un navigateur avec un moteur simulé (`ui/mock.js`).

## Compiler

Sur Windows, avec Rust et la CLI Tauri (`cargo install tauri-cli --version "^2"`) :

```
cargo tauri dev      # lancer en développement
cargo tauri build    # installeur dans target/release/bundle/nsis
```

Ou laisser GitHub Actions le faire : chaque push sur `main` produit
l'installeur et `regie-restore.exe` dans les artefacts du workflow
« Build Windows ».

## Notes

- Régie demande les droits administrateur au lancement (gestionnaire des
  tâches, Widgets et télémétrie écrivent dans HKLM).
- Les applis lancées par Régie (barre, Pulsar) héritent de ces droits.
- L'Explorateur est relancé par Windows lui-même (AutoRestartShell), avec les
  droits de l'utilisateur.
