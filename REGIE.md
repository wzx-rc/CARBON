# Régie : thème Windows Carbone et son hub de contrôle

Projet personnel : transformer Windows 11 dans le style Carbone de Julien Design
Craft (noir graphite, monochrome, traits fins), avec **Régie**, une app qui pilote
chaque élément du thème et qui peut tout couper d'un geste pour revenir au Windows
d'origine.

Usage personnel uniquement : les ressources de Julien (Pulsar, icônes, fonds) ne
sont pas redistribuables.

---

## 1. La référence visuelle

- Site : https://juliendesigncraft.vercel.app
- La capture de départ est un bureau **Mac** monté avec ses outils :
  - **Pulsar** : l'île en haut au centre (fusée pixel), le panneau Claude Code
    et les cadrans de bord (volume, luminosité).
  - **Carbone** : son thème graphite (aussi décliné pour l'app Claude desktop).
  - **Spazio** : ses dossiers Books, Design, Docs, My Space, Study et ses fonds.

### Palette Carbone (valeurs exactes, Pulsar `Core/Tema.swift`)

| Rôle | Valeur |
| --- | --- |
| Fond | `#121013` |
| Colonne / rail | `#0F0D10` |
| Cartes | `#1C191D` |
| Cartes 2, sélection, pilules | `#2A262C` |
| Texte | `#EEEBF0` |
| Texte secondaire | blanc à 56 % |
| Texte tertiaire | blanc à 34 % (grand texte ou décor seulement) |
| Bouton principal | `#E9E6EC` sur `#121013` |
| Accent | celui du système, utilisé le moins possible |

### Tokens du site (CSS)

`--bg #0E0F14`, `--card rgba(160,180,240,.06)`, `--line rgba(200,215,255,.10)`,
`--ink #F5EFE8`, accent orange `#EE6A3E`, pêche `#FFB08F`, arrondis 22 / 18 / 11 px,
police Geist, easing `cubic-bezier(.22,1,.36,1)`.

---

## 2. Les ressources de Julien (toutes gratuites)

| Dépôt | Contenu | Licence |
| --- | --- | --- |
| [pulsar](https://github.com/juliendesigncraft/pulsar) | App Mac complète (Swift) + **bêta Windows** dans `windows/` (C#/WPF : île, cadran, panneau Claude Code, fusée pixel) | PolyForm Noncommercial |
| [spazio-starter](https://github.com/juliendesigncraft/spazio-starter) | Icônes de dossiers 2048 px, fond 3456×2234, polices, thème Chrome | « Usage perso » |
| [carbon-theme-for-claude](https://github.com/juliendesigncraft/carbon-theme-for-claude) | Thème Carbone pour l'app Claude desktop | MIT |

Rien à acheter. Pulsar payant = l'app Mac signée (inutile sur Windows) ; Spazio OS
(25 €) = son tableau de bord de productivité, pas le look.

---

## 3. Les briques Windows existantes

- **Seelen UI** : environnement de bureau complet, thèmes en CSS (Rust, AGPL).
- **Rectify11** : cohérence des fenêtres système (modifie des fichiers système).
- **Windhawk** : mods qui restylent le XAML de Windows (Taskbar, Start Menu,
  File Explorer Styler).
- **YASB / Zebar** : barres du haut en CSS ; YASB a un widget de quota Claude.
- **System Informer** : référence open source pour un gestionnaire des tâches.

Personne n'a sorti de thème Windows complet avec une identité forte et cohérente :
c'est la place de ce projet.

---

## 4. Principes techniques

1. **Modifications à chaud** plutôt que remplacement de fichiers système : apps
   posées par-dessus Windows, injection façon Windhawk, registre.
2. **Tout est réversible** : avant chaque modification, l'état d'origine est lu et
   enregistré sur disque.
3. **Un interrupteur maître** retire tout et garde les préférences.
4. **Redirection de fenêtres** : `Image File Execution Options\<exe>\Debugger`
   remplace un exécutable par le nôtre (ex. `taskmgr.exe`, Ctrl+Maj+Échap compris).
   Impossible : écran Ctrl+Alt+Suppr, UAC, écran de connexion.
5. **Allègement** réversible (Widgets, Copilot, recherche web, télémétrie), sans
   suppression brutale de services.
6. **Coût** visé : quelques centaines de Mo de RAM au total, CPU quasi nul au repos ;
   un seul socle léger plutôt que plusieurs moteurs web empilés.

---

## 5. Régie, l'app

### Design retenu

Version « fine » (maquette C) : barre de titre maison avec l'interrupteur maître en
petite pastille, menu latéral à icônes au trait, Segoe UI Variable / Geist en
300-400, listes séparées par des filets plutôt que des cartes, mini-interrupteurs,
un seul élément fort : l'**aperçu schématique du bureau** qui s'allume selon les
modules actifs.

Maquettes : https://claude.ai/artifact/7eQYWYjDJx2Kndod5WNCt8

### Architecture

```
crates/regie-core     moteur : catalogue, sauvegarde de l'origine, application, retour arrière
crates/regie-restore  sortie de secours en ligne de commande (regie-restore.exe)
src-tauri             app Tauri 2 : fenêtre, commandes, raccourci d'urgence
ui                    interface HTML/CSS/JS sans dépendance (+ mock.js pour le navigateur)
extras/pulsar-carbone Theme.cs qui ajoute la palette Carbone à la bêta Pulsar
.github/workflows     build Windows automatique (installeur NSIS + regie-restore.exe)
```

Un module = une liste d'actions : valeur de registre, suppression de valeur, fond
d'écran, processus (avec variables d'environnement), fichier appartenant à Régie.
Le moteur capture l'original de chaque cible avant d'y toucher et l'enregistre dans
`%LOCALAPPDATA%\Regie\state.json`.

### Modules

| Module | Comment | Coupure |
| --- | --- | --- |
| Mode sombre et accent | Registre (Personalize, Accent, DWM) | À chaud |
| Fond Carbone | BMP généré par palette (Carbone, Dark Matte, White Matte) | À chaud |
| Barre du haut | YASB lancé avec sa config Carbone dans le dossier de Régie (`YASB_CONFIG_HOME`) | À chaud |
| Île et cadrans | Pulsar Windows lancé avec `PULSAR_THEME=carbone` et `PULSAR_ACCENT` | À chaud |
| Dock | Windhawk Taskbar Styler, thème DockLike en graphite | À chaud |
| Menu Démarrer | Windhawk Start Menu Styler, fond Carbone, sans Recommandé | À chaud |
| Explorateur | Windhawk File Explorer Styler (expérimental) | À chaud |
| Gestionnaire des tâches | Redirection IFEO vers l'exe choisi (System Informer en attendant le nôtre) | À chaud |
| Widgets, Copilot, recherche web | Stratégies du registre | Relance de l'Explorateur |
| Télémétrie | Stratégie `AllowTelemetry=0` | À chaud |
| Icônes système | À faire (fichiers système) | Redémarrage |

### Windhawk, comment Régie le pilote

- Clé racine lue dans `windhawk.ini` (dossier d'installation, section `[Storage]`,
  `RegistryKey`, par défaut `HKEY_LOCAL_MACHINE\SOFTWARE\Windhawk`).
- `<racine>\Engine\Mods\<mod>` : `Disabled` (0/1), `SettingsChangeTime`.
- `<racine>\Engine\Mods\<mod>\Settings` : `theme`, `controlStyles[i].target`,
  `controlStyles[i].styles[j]`, `styleConstants[i]`…
- Windhawk recharge le mod quand `SettingsChangeTime` change.
- Les anciens réglages de l'utilisateur sont mis de côté et restaurés au retrait.
- Windhawk et les trois mods Styler doivent être installés à la main.

### Filets de sécurité

- Coupure d'urgence : **Ctrl+Alt+Maj+R**, même fenêtre fermée.
- `regie-restore.exe` (dossier `bin` de l'installation) : remet tout sans interface,
  journal dans `%LOCALAPPDATA%\Regie\restauration.log`.
- Garde anti-plantage : deux lancements de suite sans atteindre 3 minutes ⇒ thème
  coupé au suivant.
- Point de restauration Windows en un clic.
- Lancement à l'ouverture de session (tâche planifiée, droits élevés) qui relance
  la barre et Pulsar.
- Explorateur relancé par Windows lui-même (AutoRestartShell), avec les droits de
  l'utilisateur.

### Notes

- Régie demande les droits administrateur (HKLM : gestionnaire des tâches,
  Widgets, télémétrie, Windhawk).
- Les apps lancées par Régie héritent de ces droits.
- Un YASB déjà lancé à la main garde sa propre configuration.

---

## 6. État au 28/11/2026

**Fait (v0.2)**
- Moteur complet et testé : 12 tests sur plateforme simulée (application, retour
  arrière, échec partiel, réouverture, garde anti-plantage, Windhawk, YASB).
- Tout l'espace de travail, Tauri compris, se compile pour Windows sans erreur
  (vérification de types, `cargo check`).
- Interface vérifiée dans un navigateur avec le moteur simulé.
- Workflow GitHub Actions prêt.

**Pas encore fait**
- Compilation finale (édition des liens, installeur) : à faire sur Windows ou via
  GitHub Actions.
- Aucun lancement sur un vrai Windows : à valider en priorité, surtout l'accent
  (le Graphite est très clair), les styles Windhawk et l'Explorateur.
- `Theme.cs` de Pulsar non compilé (pas de compilateur C# disponible ici).
- Module icônes système.
- Gestionnaire des tâches Régie (référence : System Informer).
- Icône de zone de notification et instance unique.

---

## 7. Prochaines étapes

1. Créer un dépôt GitHub vide (ex. `regie`) ; y pousser le code ; récupérer
   l'installeur dans les artefacts du workflow « Build Windows ».
2. Ou compiler sur le PC : Rust + `cargo install tauri-cli --version "^2"`, puis
   `cargo tauri dev` / `cargo tauri build`.
3. Premier test : point de restauration, puis activer les modules un par un en
   commençant par Apparence et Allègement.
4. Installer Windhawk + les 3 mods Styler, YASB, et compiler Pulsar avec le
   `Theme.cs` Carbone ; renseigner les chemins dans Sources.
5. Ajuster les styles Windhawk à l'écran.
6. Attaquer le gestionnaire des tâches Régie.

## 8. Compiler et tester

```
cargo test -p regie-core     # tests du moteur (n'importe quel OS)
cargo tauri dev              # app en développement (Windows)
cargo tauri build            # installeur dans target/release/bundle/nsis
```

`ui/index.html` s'ouvre aussi directement dans un navigateur avec le moteur simulé.
