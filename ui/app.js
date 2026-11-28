// Régie : interface. Aucune dépendance, rendu par gabarits.
(() => {
  "use strict";

  const T = window.__TAURI__;
  const invoke = T ? T.core.invoke : window.RegieMock.invoke;
  const listen = T ? T.event.listen : window.RegieMock.listen;

  const I = {
    home: "M2.5 7.5 8 3l5.5 4.5V13h-11z", drop: "M8 2.5s4 4.2 4 7a4 4 0 0 1-8 0c0-2.8 4-7 4-7z",
    screen: "M2 3h12v8H2zM6 14h4M8 11v3", bar: "M2 3h12v10H2zM2 5.5h12", dock: "M2 3h12v10H2zM4.5 10.5h4",
    ile: "M6 4.5h4a1.25 1.25 0 0 1 0 2.5H6a1.25 1.25 0 0 1 0-2.5zM2.5 2.5h11v11h-11z",
    dial: "M8 2.5a5.5 5.5 0 1 1 0 11 5.5 5.5 0 0 1 0-11zM8 5v3", start: "M3 3h4v4H3zM9 3h4v4H9zM3 9h4v4H3zM9 9h4v4H9z",
    folder: "M2 4.5h4l1.5 1.5H14v6.5H2z", pulse: "M1.5 8.5h3l1.5-4 3 7 1.5-3h4",
    image: "M2.5 3h11v10h-11zM2.5 11l3.5-3.5 3 3 2-2 2.5 2.5", widgets: "M2.5 2.5h5v5h-5zM9.5 2.5h4v11h-4zM2.5 9.5h5v4h-5z",
    spark: "M8 2v3M8 11v3M2 8h3M11 8h3M4 4l2 2M10 10l2 2M12 4l-2 2M6 10l-2 2",
    search: "M7 2.5a4.5 4.5 0 1 1 0 9 4.5 4.5 0 0 1 0-9zM10.5 10.5 14 14", signal: "M3 13v-3M6.5 13V7M10 13V4.5M13.5 13v-10.5",
    shield: "M8 2l5 2v4c0 3-2.2 5-5 6-2.8-1-5-3-5-6V4z", leaf: "M3 13c0-6 4-9.5 10-10-.5 6-4 10-10 10zM3 13l5-5",
    bolt: "M9 1.5 3.5 9H8l-1 5.5L12.5 7H8z", restart: "M3 8a5 5 0 1 0 1.5-3.5M3 2.5V5h2.5",
    key: "M5.5 7a3 3 0 1 1 0 .1M8.5 8h6M12.5 8v2.5", link: "M6.5 9.5l3-3M5 7.5 3.8 8.7a2.5 2.5 0 0 0 3.5 3.5L8.5 11M11 8.5l1.2-1.2a2.5 2.5 0 0 0-3.5-3.5L7.5 5",
    info: "M8 2.5a5.5 5.5 0 1 1 0 11 5.5 5.5 0 0 1 0-11zM8 7.5v3.5M8 5.2v.1", warn: "M8 2.5 14 13H2zM8 6.5v3M8 11.2v.1",
    x: "M4 4l8 8M12 4l-8 8", power: "M8 2v5M4.6 4.2a5 5 0 1 0 6.8 0",
  };
  const ico = (k, cls = "") => `<svg class="ico ${cls}" viewBox="0 0 16 16" aria-hidden="true"><path d="${I[k] || I.info}"/></svg>`;
  const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));

  const ACCENTS = [["Graphite", "#E9E6EC"], ["Accent bleu", "#8FC7FF"], ["Ambre", "#E3BC79"], ["Corail", "#EE6A3E"], ["Pêche", "#FFB08F"]];
  const PALETTES = [["Carbone", "Carbone"], ["DarkMatte", "Dark Matte"], ["WhiteMatte", "White Matte"]];
  const IMPACT = {
    hot: ["bolt", "Se coupe à chaud"],
    explorer: ["restart", "Relance l'Explorateur quelques secondes"],
    reboot: ["restart", "Demande un redémarrage de Windows"],
  };
  const SECTIONS = [
    { head: "Général" },
    { id: "overview", label: "Vue d'ensemble", icon: "home" },
    { id: "apparence", label: "Apparence", icon: "drop", group: "apparence" },
    { head: "Modules" },
    { id: "interface", label: "Interface", icon: "ile", group: "interface" },
    { id: "fenetres", label: "Fenêtres", icon: "start", group: "fenetres" },
    { id: "allegement", label: "Allègement", icon: "leaf", group: "allegement" },
    { head: "Système" },
    { id: "sources", label: "Sources", icon: "link" },
    { id: "securite", label: "Sécurité", icon: "shield" },
    { id: "journal", label: "Journal", icon: "pulse" },
  ];

  let view = null;
  let section = "overview";
  let query = "";
  let busy = false;
  let journal = null;

  async function loadJournal() {
    try {
      journal = await invoke("get_journal", { lines: 400 });
    } catch (e) {
      journal = { path: "", lines: [`Journal illisible : ${e}`] };
    }
    if (section === "journal") renderContent();
  }

  const $ = (sel) => document.querySelector(sel);

  // ---------- Appels au moteur ----------
  async function call(cmd, args = {}) {
    if (busy) return;
    busy = true;
    document.body.classList.add("busy");
    try {
      const reply = await invoke(cmd, args);
      apply(reply);
    } catch (e) {
      toast({ level: "error", text: String(e) });
    } finally {
      busy = false;
      document.body.classList.remove("busy");
    }
  }

  function apply(reply) {
    if (!reply) return;
    view = reply.view;
    (reply.report?.notes || []).forEach(toast);
    render();
  }

  // ---------- Notifications ----------
  function toast(n) {
    const el = document.createElement("div");
    el.className = `toast ${n.level}`;
    const icon = n.level === "info" ? "info" : "warn";
    el.innerHTML = `${ico(icon)}<span>${esc(n.text)}</span><button aria-label="Fermer">${ico("x")}</button>`;
    el.querySelector("button").onclick = () => el.remove();
    $("#toasts").appendChild(el);
    if (n.level === "info") setTimeout(() => el.remove(), 5000);
    if (n.level === "warn") setTimeout(() => el.remove(), 9000);
  }

  // ---------- Rendu ----------
  function render() {
    if (!view) return;
    const m = $("#master");
    m.setAttribute("aria-pressed", String(view.master));
    $("#master-label").textContent = view.master ? "Carbone actif" : "Thème coupé";
    const badge = $("#platform-badge");
    if (view.platform !== "windows") { badge.hidden = false; badge.textContent = "Simulation"; }
    else if (!view.elevated) { badge.hidden = false; badge.textContent = "Sans droits admin"; }
    else badge.hidden = true;
    renderNav();
    renderContent();
  }

  function renderNav() {
    const counts = {};
    view.modules.forEach((mod) => { if (mod.applied) counts[mod.group] = (counts[mod.group] || 0) + 1; });
    $("#nav").innerHTML = `
      <label class="search">${ico("search")}<input id="q" placeholder="Rechercher un réglage" aria-label="Rechercher un réglage" value="${esc(query)}"></label>
      ${SECTIONS.map((s) => s.head
        ? `<div class="nav-head">${s.head}</div>`
        : `<button class="nav-item" data-section="${s.id}" ${s.id === section ? 'aria-current="page"' : ""}>${ico(s.icon)}${s.label}${s.group && counts[s.group] ? `<span class="count">${counts[s.group]}</span>` : ""}</button>`
      ).join("")}
      <div class="sidebar-foot">Coupure d'urgence : <kbd>Ctrl+Alt+Maj+R</kbd>, même fenêtre fermée.</div>`;
    $("#nav").querySelectorAll("[data-section]").forEach((b) => (b.onclick = () => { section = b.dataset.section; query = ""; render(); $("#content").focus(); if (section === "journal") loadJournal(); }));
    const q = $("#q");
    q.oninput = () => { query = q.value; renderContent(); };
    if (query) { q.focus(); q.setSelectionRange(query.length, query.length); }
  }

  function moduleRow(mod, wide = false) {
    const [impIcon, impText] = IMPACT[mod.impact];
    const waiting = mod.enabled && view.master && !mod.applied && mod.wired;
    const desc = mod.blocked && (mod.enabled || !mod.wired)
      ? `<div class="row-desc ${mod.wired ? "warn" : ""}">${esc(mod.wired ? mod.blocked : mod.desc)}</div>`
      : `<div class="row-desc">${esc(mod.desc)}</div>`;
    const control = mod.wired
      ? `<button class="toggle" role="switch" aria-checked="${mod.enabled}" data-module="${mod.id}" aria-label="${mod.enabled ? "Couper" : "Activer"} ${esc(mod.name)}"><span class="switch"><span class="knob"></span></span></button>`
      : `<span class="soon">Bientôt</span>`;
    return `<div class="row ${mod.applied ? "applied" : ""}" title="${waiting && mod.blocked ? esc(mod.blocked) : ""}">
      <span class="tile">${ico(mod.icon)}</span>
      <div class="row-text"><div class="row-name">${esc(mod.name)}<span class="imp-${mod.impact}" title="${impText}" role="img" aria-label="${impText}">${ico(impIcon)}</span></div>${desc}</div>
      ${control}</div>`;
  }

  function groupsHtml(filter) {
    const order = ["apparence", "interface", "fenetres", "allegement"];
    const q = query.trim().toLowerCase();
    return order.map((g) => {
      let mods = view.modules.filter((x) => x.group === g && (!filter || filter === g));
      if (q) mods = mods.filter((x) => (x.name + " " + x.desc).toLowerCase().includes(q));
      if (!mods.length) return "";
      return `<section>${filter ? "" : `<h2>${esc(mods[0].group_label)}</h2>`}<div class="list">${mods.map((x) => moduleRow(x, !!filter)).join("")}</div></section>`;
    }).join("");
  }

  function preview() {
    const on = (id) => view.master && view.modules.find((x) => x.id === id)?.applied;
    const o = (id) => (on(id) ? 1 : 0.1);
    const pal = view.palette === "DarkMatte" ? "dark-matte" : view.palette === "WhiteMatte" ? "white-matte" : "";
    const shell = on("bar") || on("ile");
    return `<figure class="preview-wrap">
      <div class="preview ${view.master ? "" : "off"}" role="img" aria-label="Aperçu du bureau avec les modules actifs">
        <div class="wall ${pal}" style="opacity:${on("wallpaper") ? 1 : 0}"></div>
        <div class="el pv-bar" style="opacity:${o("bar")}"><span class="g"><i style="width:16px"></i><i style="width:10px"></i><i style="width:10px"></i></span><span class="g"><i style="width:6px"></i><i style="width:6px"></i><i style="width:18px"></i></span></div>
        <div class="el pv-ile" style="opacity:${o("ile")}"><svg width="9" height="14" viewBox="0 0 9 14" aria-hidden="true"><path d="M4.5 0 7 5v4H2V5z" fill="#D9D6DC"/><path d="M3 9h3v3l-1.5 2L3 12z" fill="#8A868D"/></svg></div>
        <div class="el pv-dial" style="opacity:${o("ile")}"><span></span></div>
        <div class="el pv-panel" style="opacity:${o("ile")}"><i style="width:46px;background:rgba(238,235,240,.55)"></i><i style="width:64px"></i><i style="width:52px"></i></div>
        <div class="el pv-icons ${on("icons") ? "on" : ""}"><span></span><span></span><span></span><span></span></div>
        <div class="el pv-dock" style="opacity:${o("dock")}"><i></i><i></i><i></i><i></i><i></i></div>
        <div class="el pv-taskbar" style="opacity:${on("dock") ? 0 : 1}"><i></i><i></i><i></i><i></i><i></i></div>
      </div>
      <figcaption>${shell || on("wallpaper") ? "Aperçu en direct : chaque élément s'éteint quand son module est coupé." : "Aperçu en direct : ici, Windows tel qu'il est aujourd'hui."}</figcaption>
    </figure>`;
  }

  function appearanceControls() {
    const accent = (view.accent || "").toUpperCase();
    const named = ACCENTS.find(([, h]) => h === accent);
    return `
      <div><div class="field-label">Palette</div><div class="tabs" role="radiogroup" aria-label="Palette">
        ${PALETTES.map(([k, l]) => `<button class="tab" role="radio" aria-checked="${view.palette === k}" data-palette="${k}">${l}</button>`).join("")}
      </div></div>
      <div><div class="field-label">Accent</div><div class="swatches" role="radiogroup" aria-label="Couleur d'accent">
        ${ACCENTS.map(([n, h]) => `<button class="swatch" role="radio" aria-checked="${h === accent}" aria-label="${n}" title="${n}" data-accent="${h}" style="background:${h}"></button>`).join("")}
        <span class="swatch-name">${named ? named[0] : accent}</span>
      </div></div>`;
  }

  function renderContent() {
    const c = $("#content");
    const s = SECTIONS.find((x) => x.id === section);
    const active = view.modules.filter((x) => x.applied).length;
    let html = "";
    if (section === "overview") {
      html = `<div><h1>Vue d'ensemble</h1><p class="lede">${view.master
        ? `${active} modules actifs sur ${view.wired} disponibles. Tout se coupe depuis le bouton en haut à droite.`
        : "Windows d'origine. Tes réglages sont gardés pour la prochaine activation."}</p></div>
        <div class="overview-top">${preview()}<div class="side">${appearanceControls()}
          <div class="safety">
            <div>${ico("shield")}Chaque changement garde une copie de l'état d'origine</div>
            <div>${ico("restart")}Retour à Windows d'origine après deux démarrages instables</div>
            <div>${ico("key")}Coupure d'urgence : Ctrl+Alt+Maj+R</div>
          </div></div></div>
        <div class="groups ${view.master ? "" : "dim"}">${groupsHtml(null)}</div>`;
    } else if (s && s.group) {
      const intro = {
        apparence: "Les couleurs de Windows et le fond d'écran. Tout s'applique à chaud.",
        interface: "Les éléments posés sur le bureau : barre, île, cadrans, dock.",
        fenetres: "Ce qui touche aux fenêtres de Windows elles-mêmes.",
        allegement: "Ce que Windows charge sans que tu t'en serves. Chaque option se rétablit d'un clic.",
      }[s.group];
      html = `<div><h1>${s.label}</h1><p class="lede">${intro}</p></div>
        ${s.group === "apparence" ? `<div class="side" style="max-width:520px">${appearanceControls()}
          <div><div class="field-label">Couleur personnalisée</div><input class="hex" id="hex" value="${esc(view.accent)}" aria-label="Couleur d'accent en hexadécimal" spellcheck="false"></div></div>` : ""}
        <div class="groups wide ${view.master ? "" : "dim"}" style="grid-template-columns:minmax(0,760px)">${groupsHtml(s.group)}</div>`;
    } else if (section === "sources") {
      const src = view.sources || {};
      const field = (key, title, hint, ph) => `<div class="form-row">
          <div class="row-text"><div class="row-name">${title}</div><div class="row-desc wide" style="white-space:normal">${hint}</div></div>
          <input class="path" data-source="${key}" value="${esc(src[key] || "")}" placeholder="${ph}" spellcheck="false" aria-label="Chemin de ${title}"></div>`;
      html = `<div><h1>Sources</h1><p class="lede">Les applis externes que Régie pilote pour toi. Colle le chemin complet, puis Entrée.</p></div>
        <div class="form">
          ${field("bar", "Barre du haut", "YASB, Zebar ou une autre barre.", "C:\\Program Files\\YASB\\yasb.exe")}
          ${field("pulsar", "Pulsar pour Windows", "L'île, les cadrans et le panneau Claude Code.", "C:\\Outils\\Pulsar\\Pulsar.exe")}
          ${field("taskmgr", "Gestionnaire des tâches", "Remplace taskmgr.exe. En attendant celui de Régie : System Informer, par exemple.", "C:\\Program Files\\SystemInformer\\SystemInformer.exe")}
          ${field("windhawk", "Dossier de Windhawk", "Pour le dock, le menu Démarrer et l'Explorateur. Laisse vide si Windhawk est installé à l'emplacement par défaut. Installe aussi les mods Taskbar Styler, Start Menu Styler et File Explorer Styler.", "C:\\Program Files\\Windhawk")}
        </div>`;
    } else if (section === "securite") {
      html = `<div><h1>Sécurité</h1><p class="lede">Les filets qui te ramènent toujours à un Windows qui marche.</p></div>
        <div class="form">
          <div class="form-row"><div class="row-text"><div class="row-name">Coupure d'urgence</div><div class="row-desc" style="white-space:normal">Retire tout de suite toutes les personnalisations. Aussi avec Ctrl+Alt+Maj+R.</div></div><button class="btn danger" id="panic">${ico("power")}Tout couper</button></div>
          <div class="form-row"><div class="row-text"><div class="row-name">Point de restauration</div><div class="row-desc" style="white-space:normal">Une sauvegarde système complète avant de grosses modifications. Windows en accepte un par 24 h.</div></div><button class="btn" id="rp">${ico("shield")}Créer</button></div>
          <div class="form-row"><div class="row-text"><div class="row-name">Lancer au démarrage</div><div class="row-desc" style="white-space:normal">Relance la barre et Pulsar à l'ouverture de session, et active la garde anti-plantage.</div></div><button class="toggle" role="switch" aria-checked="${view.autostart}" id="autostart" aria-label="Lancer Régie au démarrage"><span class="switch"><span class="knob"></span></span></button></div>
          <div class="form-row"><div class="row-text"><div class="row-name">Sortie de secours</div><div class="row-desc" style="white-space:normal">Si Régie ne s'ouvre plus : lance regie-restore.exe, dans le dossier bin de l'installation (C:\\Program Files\\Regie\\bin). Il remet Windows d'origine sans interface.</div></div></div>
          <div class="form-row"><div class="row-text"><div class="row-name">Données</div><div class="mono-path">${esc(view.data_dir)}</div></div></div>
        </div>`;
    } else if (section === "journal") {
      const lines = journal ? journal.lines : ["Chargement…"];
      const cls = (l) => /\[erreur\]|: ÉCHEC/.test(l) ? "err" : /\[attention\]|avertissements/.test(l) ? "warn" : /\[détail\]/.test(l) ? "detail" : "";
      html = `<div><h1>Journal</h1><p class="lede">Tout ce que Régie a fait, les erreurs comprises, du plus ancien au plus récent. Heures en UTC.</p></div>
        <div class="journal-bar"><button class="btn" id="j-refresh">${ico("restart")}Actualiser</button><button class="btn" id="j-copy">${ico("link")}Copier</button>
          <span class="mono-path">${esc(view.journal_path || "")}</span></div>
        <pre class="journal" id="j-pre">${lines.map((l) => `<span class="${cls(l)}">${esc(l)}</span>`).join("\n")}</pre>`;
    }
    c.innerHTML = html;
    bind(c);
    const pre = c.querySelector("#j-pre");
    if (pre) pre.scrollTop = pre.scrollHeight;
  }

  function bind(c) {
    c.querySelectorAll("[data-module]").forEach((b) => (b.onclick = () => call("set_module", { id: b.dataset.module, on: b.getAttribute("aria-checked") !== "true" })));
    c.querySelectorAll("[data-palette]").forEach((b) => (b.onclick = () => call("set_palette", { palette: b.dataset.palette })));
    c.querySelectorAll("[data-accent]").forEach((b) => (b.onclick = () => call("set_accent", { hex: b.dataset.accent })));
    c.querySelectorAll("[data-source]").forEach((inp) => {
      const save = () => { if (inp.value !== ((view.sources || {})[inp.dataset.source] || "")) call("set_source", { key: inp.dataset.source, path: inp.value }); };
      inp.onkeydown = (e) => { if (e.key === "Enter") inp.blur(); };
      inp.onblur = save;
    });
    const hex = c.querySelector("#hex");
    if (hex) hex.onkeydown = (e) => { if (e.key === "Enter") call("set_accent", { hex: hex.value.startsWith("#") ? hex.value : "#" + hex.value }); };
    const p = c.querySelector("#panic"); if (p) p.onclick = () => call("panic");
    const rp = c.querySelector("#rp"); if (rp) rp.onclick = () => call("restore_point");
    const as = c.querySelector("#autostart"); if (as) as.onclick = () => call("set_autostart", { on: !view.autostart });
    const jr = c.querySelector("#j-refresh"); if (jr) jr.onclick = loadJournal;
    const jc = c.querySelector("#j-copy");
    if (jc) jc.onclick = async () => {
      try { await navigator.clipboard.writeText((journal?.lines || []).join("\n")); toast({ level: "info", text: "Journal copié." }); }
      catch (e) { toast({ level: "error", text: `Copie impossible : ${e}` }); }
    };
  }

  // ---------- Fenêtre ----------
  $("#master").onclick = () => call("set_master", { on: !view?.master });
  const win = T ? T.window.getCurrentWindow() : null;
  $("#win-min").onclick = () => win && win.minimize();
  $("#win-max").onclick = () => win && win.toggleMaximize();
  $("#win-close").onclick = () => win && win.close();

  listen("regie://update", (e) => apply(e.payload));
  invoke("get_view").then(apply).catch((e) => toast({ level: "error", text: String(e) }));
})();
