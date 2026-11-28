// Simulation du moteur pour ouvrir l'interface dans un navigateur, hors de l'app.
// Dans Régie (Tauri), ce fichier n'est pas utilisé : window.__TAURI__ existe.
(() => {
  if (window.__TAURI__) return;
  const C = [
    ["appearance", "Mode sombre et accent", "Palette et couleur d'accent de Windows", "apparence", "Apparence", "drop", "hot", true, true],
    ["wallpaper", "Fond Carbone", "Fond d'écran généré pour la palette", "apparence", "Apparence", "screen", "hot", true, true],
    ["bar", "Barre du haut", "Menu, Git, réseau, horloge", "interface", "Interface", "bar", "hot", true, true],
    ["ile", "Île et cadrans", "Pulsar : Claude Code, volume, luminosité", "interface", "Interface", "ile", "hot", true, true],
    ["dock", "Dock", "Barre des tâches flottante en graphite (Windhawk)", "interface", "Interface", "dock", "hot", true, true],
    ["start", "Menu Démarrer", "Carbone, sans section Recommandé (Windhawk)", "fenetres", "Fenêtres", "start", "hot", true, true],
    ["explorer", "Explorateur", "Fonds et volets en Carbone (Windhawk)", "fenetres", "Fenêtres", "folder", "hot", true, true],
    ["taskmgr", "Gestionnaire des tâches", "Remplace taskmgr.exe, Ctrl+Maj+Échap compris", "fenetres", "Fenêtres", "pulse", "hot", true, false],
    ["icons", "Icônes système", "Dossiers et icônes en graphite", "fenetres", "Fenêtres", "image", "reboot", false, false],
    ["widgets", "Widgets", "Coupe le panneau Widgets", "allegement", "Allègement", "widgets", "explorer", true, true],
    ["copilot", "Copilot", "Retiré de la barre et du système", "allegement", "Allègement", "spark", "explorer", true, true],
    ["search", "Recherche web", "Démarrer ne cherche plus sur Bing", "allegement", "Allègement", "search", "explorer", true, true],
    ["telemetry", "Télémétrie", "Collecte de données réduite au minimum", "allegement", "Allègement", "signal", "hot", true, false],
  ];
  const st = { master: true, palette: "Carbone", accent: "#E9E6EC", sources: { pulsar: "C:\\Outils\\Pulsar\\Pulsar.exe" }, autostart: false, enabled: {}, applied: {} };
  C.forEach((c) => (st.enabled[c[0]] = c[8]));
  const needsSource = { bar: "bar", ile: "pulsar", taskmgr: "taskmgr" };
  const blocked = (c) => {
    if (!c[7]) return "Pas encore branché : arrive dans une prochaine version.";
    const k = needsSource[c[0]];
    if (k && !st.sources[k]) return "Indique le chemin dans Sources.";
    return null;
  };
  const sync = () => C.forEach((c) => (st.applied[c[0]] = st.master && st.enabled[c[0]] && !blocked(c)));
  sync();
  const view = () => ({
    master: st.master, platform: "simulation", elevated: true, palette: st.palette, accent: st.accent, sources: st.sources, autostart: st.autostart,
    modules: C.map((c) => ({ id: c[0], name: c[1], desc: c[2], group: c[3], group_label: c[4], icon: c[5], impact: c[6], wired: c[7], enabled: !!st.enabled[c[0]], applied: !!st.applied[c[0]], blocked: blocked(c) })),
    active: 0, wired: C.filter((c) => c[7]).length, data_dir: "C:\\Users\\Romain\\AppData\\Local\\Regie", journal_path: "C:\\Users\\Romain\\AppData\\Local\\Regie\\journal.log",
  });
  const note = (text, level = "info") => ({ notes: [{ level, text }] });
  const handlers = {
    get_view: () => ({ notes: [] }),
    set_master: ({ on }) => { st.master = on; sync(); return note(on ? "Thème activé." : "Thème coupé : Windows est revenu à son état d'origine."); },
    set_module: ({ id, on }) => { st.enabled[id] = on; sync(); return { notes: [] }; },
    set_palette: ({ palette }) => { st.palette = palette; return { notes: [] }; },
    set_accent: ({ hex }) => { st.accent = hex.toUpperCase(); return { notes: [] }; },
    set_source: ({ key, path }) => { if (path) st.sources[key] = path; else delete st.sources[key]; sync(); return { notes: [] }; },
    set_autostart: ({ on }) => { st.autostart = on; return note(on ? "Régie se lancera à l'ouverture de session." : "Régie ne se lance plus au démarrage."); },
    restore_point: () => note("Point de restauration créé."),
    get_journal: () => null,
    panic: () => { st.master = false; sync(); return note("Coupure d'urgence : toutes les personnalisations sont retirées."); },
  };
  window.RegieMock = {
    invoke: async (cmd, args) => {
      if (cmd === "get_journal") return { path: "C:\\Users\\Romain\\AppData\\Local\\Regie\\journal.log", lines: ["2026-11-28 17:15:02Z [info] Ouverture du moteur (v0.2.0, simulation, admin)", "2026-11-28 17:15:40Z [cmd] Module widgets ON : ÉCHEC", "2026-11-28 17:15:40Z [erreur]   Widgets : Accès refusé. (os error 5)"] };
      const report = handlers[cmd](args || {}); return { view: view(), report }; },
    listen: () => Promise.resolve(() => {}),
  };
})();
