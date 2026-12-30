// Orbit : écrans et logique de l'interface.
(function () {
  const $ = (s, r) => (r || document).querySelector(s);
  const dec = (s) => String(s || '').replace(/&(quot|amp|lt|gt|apos|nbsp|#x27|#\d+);/g, (m, e) => ({ quot: '"', amp: '&', lt: '<', gt: '>', apos: "'", nbsp: ' ', '#x27': "'" }[e] ?? String.fromCharCode(+e.slice(1))));
  const sw = (on) => `<span class="sw ${on ? 'on' : ''}"></span>`; // curseur des réglages
  const esc = (s) => String(s == null ? '' : s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  // Les symboles de boutons et la barre d'aide ne s'affichent qu'avec une manette ; les raccourcis clavier sont listés dans les Réglages
  const G = (a, s) => (Input.mode === 'pad' ? Input.glyph(a, s) : '');
  const syncMode = () => document.body.classList.toggle('padmode', Input.mode === 'pad');

  const newAdd = () => ({ step: 'browse', path: '', parent: null, entries: [], places: [], hist: [], fwd: [], find: '', typed: null, selected: '', loading: true, file: '', title: '', args: '', cands: [], idx: -1, busy: false });
  const S = {
    games: [], scanning: false, enriching: 0, update: { current: '', latest: '', available: false, ready: false, can_self_update: false, error: '', checked_at: 0 }, update_checking: false, settings: { fullscreen: false, sounds: true }, battery: { present: false }, steam_found: true, epic_found: false,
    screen: 'home', prev: 'home', sel: null, detail: null,
    filter: 'all', sort: 'recent', query: '',
    add: newAdd(),
    modal: null,
    igdb: { configured: false, client_id: '' }, igdbForm: { id: '', secret: '', busy: false },
  };
  const SOURCES = [['all', 'Tous les jeux'], ['steam', 'Steam'], ['epic', 'Epic Games'], ['ubisoft', 'Ubisoft Connect'], ['gog', 'GOG Galaxy'], ['ea', 'EA app'], ['heroic', 'Heroic'], ['lutris', 'Lutris'], ['custom', 'Personnalisés']];
  // Ces deux sources n'apparaissent dans la liste que si elles contiennent des jeux
  const shownSources = () => SOURCES.filter(([k]) => !['heroic', 'lutris'].includes(k) || S.filter === k || S.games.some((g) => g.source === k));
  const PROV_FULL = { steam: 'magasin Steam', gog: 'catalogue GOG', wikipedia: 'Wikipédia', lutris: 'Lutris', igdb: 'IGDB' };
  const PROV_SHORT = { steam: 'Steam', gog: 'GOG', wikipedia: 'Wikipédia', lutris: 'Lutris', igdb: 'IGDB' };
  const SRC_NAME = { steam: 'Steam', epic: 'Epic Games', ubisoft: 'Ubisoft Connect', gog: 'GOG Galaxy', ea: 'EA app', heroic: 'Heroic', lutris: 'Lutris', custom: 'Perso' };
  const LAUNCHER = { steam: 'Steam', epic: 'Epic Games Launcher', ubisoft: 'Ubisoft Connect', ea: 'EA app', heroic: 'Heroic Games Launcher', lutris: 'Lutris' };

  // ---------------------------------------------------------------- utilitaires

  async function api(path, body) {
    try {
      const r = await fetch(path, body === undefined ? {} : { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
      const j = await r.json();
      if (!r.ok) throw new Error(j.error || 'erreur');
      return j;
    } catch (e) {
      toast(e.message || 'Erreur de communication');
      return null;
    }
  }

  let toastTimer = 0;
  function toast(msg, ms) {
    const t = $('#toast');
    if (!t) return;
    t.textContent = msg;
    t.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => t.classList.remove('show'), ms || 3200);
  }

  const hash = (s) => { let h = 2166136261; for (const c of s) { h ^= c.charCodeAt(0); h = Math.imul(h, 16777619); } return h >>> 0; };
  const PALETTES = [['#e4572e', '#f2c14e', '#1a1208'], ['#1d1d1b', '#e63946', '#ffffff'], ['#cfe3ec', '#3a6ea5', '#0e2233'], ['#f2e94e', '#1a1a1a', '#111111'], ['#2b59c3', '#ff8a00', '#ffffff'], ['#0f3d2e', '#e0d9b8', '#f3efd9'], ['#7b2cbf', '#ffd6ff', '#ffffff'], ['#e9e6df', '#1a1a1a', '#111111'], ['#f08a24', '#1f3a5f', '#111111'], ['#2f2f35', '#f4a300', '#ffffff'], ['#b23a2a', '#f1e3c4', '#ffffff'], ['#0f6b4f', '#e63946', '#ffffff']];
  function motif(m, c) {
    return ({
      sun: `radial-gradient(circle at 50% 36%, ${c} 0 26%, transparent 26.5%)`,
      stripes: `repeating-linear-gradient(90deg, ${c} 0 16px, transparent 16px 34px)`,
      half: `linear-gradient(180deg, ${c} 0 42%, transparent 42%)`,
      tri: `linear-gradient(135deg, ${c} 0 46%, transparent 46%)`,
      ring: `radial-gradient(circle at 50% 38%, transparent 0 20%, ${c} 20% 29%, transparent 29.5%)`,
      bars: `linear-gradient(90deg, ${c} 0 28%, transparent 28%)`,
    })[m];
  }
  const MOTIFS = ['sun', 'stripes', 'half', 'tri', 'ring', 'bars'];
  /** Fond uni de remplacement quand un jeu n'a pas encore de jaquette */
  function flat(title) {
    const h = hash(title || '?');
    const p = PALETTES[h % PALETTES.length];
    return { bg: `${motif(MOTIFS[(h >>> 4) % MOTIFS.length], p[1])}, ${p[0]}`, ink: p[2] };
  }

  const artUrl = (g, f) => `/art/${g.safe_id}/${f}?v=${g.meta.art.rev || 0}`;
  const FAV = '<i class="fav" title="Favori"><svg width="14" height="14" viewBox="0 0 24 24" fill="#fff"><path d="M12 3l2.7 5.8 6.3.8-4.6 4.4 1.2 6.3L12 17.2 6.4 20.3l1.2-6.3L3 9.6l6.3-.8z"/></svg></i>';
  function coverHTML(g) {
    const f = flat(g.title);
    const a = g.meta.art;
    const fav = g.favorite ? FAV : '';
    if (a.cover && !a.cover_portrait) {
      // Pas de jaquette verticale : bannière assombrie + logo (ou titre), comme dans Steam
      const bg = artUrl(g, a.hero ? 'hero.jpg' : 'cover.jpg');
      const mark = a.logo ? `<img class="lg" src="${artUrl(g, 'logo.png')}" alt="" onerror="this.remove()">` : `<span class="tt">${esc(g.title)}</span>`;
      return `<div class="cover comp" style="background:${f.bg}"><img class="bg" src="${bg}" alt="" loading="lazy" onerror="this.remove()">${mark}${fav}</div>`;
    }
    const img = a.cover ? `<img src="${artUrl(g, 'cover.jpg')}" alt="" loading="lazy" onerror="this.remove()">` : '';
    return `<div class="cover flat" style="background:${f.bg};color:${f.ink}"><span>${esc(g.title)}</span>${img}${fav}</div>`;
  }
  function artHTML(g) {
    const f = flat(g.title);
    if (g.meta.art.hero) return `<div class="art" style="background:${f.bg}"><img src="${artUrl(g, 'hero.jpg')}" alt="" onerror="this.remove()">${g.meta.art.logo ? `<img class="lg" src="${artUrl(g, 'logo.png')}" alt="" onerror="this.remove()">` : ''}</div>`;
    return `<div class="art" style="background:${f.bg};color:${f.ink}"><span class="t">${esc(g.title)}</span></div>`;
  }

  function fmtPlay(sec) {
    if (!sec || sec < 60) return 'Pas encore joué';
    const m = Math.round(sec / 60);
    if (m < 60) return `${m} min`;
    const h = sec / 3600;
    return `${h < 10 ? h.toFixed(1).replace('.', ',') : Math.round(h)} h`;
  }
  function fmtLast(ts) {
    if (!ts) return 'Jamais';
    const d = Math.floor((Date.now() / 1000 - ts) / 86400);
    if (d <= 0) return "Aujourd'hui";
    if (d === 1) return 'Hier';
    if (d < 14) return `Il y a ${d} jours`;
    if (d < 60) return `Il y a ${Math.round(d / 7)} semaines`;
    return `Il y a ${Math.round(d / 30)} mois`;
  }
  const metaLine = (g) => [g.meta.developer, g.meta.year, fmtPlay(g.play_seconds)].filter(Boolean).join(' · ');
  const genres = (g) => (g.meta.genres && g.meta.genres.length ? g.meta.genres.slice(0, 3).join(' · ') : SRC_NAME[g.source]);
  const byId = (id) => S.games.find((g) => g.id === id);

  function recent() {
    return [...S.games].sort((a, b) => b.last_played - a.last_played || b.added - a.added || a.title.localeCompare(b.title));
  }
  function filtered() {
    let l = S.filter === 'all' ? [...S.games] : S.games.filter((g) => g.source === S.filter);
    const q = S.query.trim().toLowerCase();
    if (q) l = l.filter((g) => g.title.toLowerCase().includes(q) || (g.meta.developer || '').toLowerCase().includes(q) || (g.meta.genres || []).join(' ').toLowerCase().includes(q));
    if (S.sort === 'az') l.sort((a, b) => a.title.localeCompare(b.title));
    else if (S.sort === 'time') l.sort((a, b) => b.play_seconds - a.play_seconds);
    else l = l.sort((a, b) => b.last_played - a.last_played || b.added - a.added || a.title.localeCompare(b.title));
    return l;
  }
  const SORT_NAME = { recent: 'récents', az: 'A → Z', time: 'temps de jeu' };

  // ---------------------------------------------------------------- écrans

  function topHTML() {
    const cur = S.screen === 'detail' ? 'library' : S.screen;
    const tabs = [['home', 'Accueil'], ['library', 'Bibliothèque'], ['add', 'Ajouter'], ['settings', 'Réglages']];
    const busy = S.scanning || S.enriching > 0 || S.update.ready;
    return `<header class="top"><div class="brand"><svg class="logo" width="32" height="32" viewBox="0 0 340 340" fill="none" aria-hidden="true"><path d="M170 18L301.4 94v152L170 322 38.6 246V94z" stroke="currentColor" stroke-width="26" stroke-linejoin="miter"/><path d="M131 108v124l104-62z" fill="currentColor"/></svg><span>Orbit</span></div>
      <nav class="tabs"><span class="sh">${G('lb')}</span>${tabs.map(([k, l]) => `<button class="tab ${k === cur ? 'on' : ''}" tabindex="-1" data-k="tab:${k}" data-act="go" data-to="${k}">${l}</button>`).join('')}<span class="sh">${G('rb')}</span></nav>
      <div class="sys">${busy ? `<span class="stat"><i class="dot"></i>${syncText()}</span>` : ''}${battHTML()}<b id="clock">${clock()}</b>
      <button class="fsbtn" tabindex="-1" data-act="fullscreen" aria-label="${S.settings.fullscreen ? 'Quitter le plein écran' : 'Plein écran'}" title="${S.settings.fullscreen ? 'Quitter le plein écran (F11)' : 'Plein écran (F11)'}">${fsIcon(S.settings.fullscreen)}</button></div></header>`;
  }
  // Coins qui s'écartent (entrer en plein écran) ou se resserrent (en sortir)
  const fsIcon = (on) => `<svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${on
    ? '<path d="M9 4v5H4M15 4v5h5M9 20v-5H4M15 20v-5h5"/>'
    : '<path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/>'}</svg>`;
  // Batterie (portables seulement) : niveau, éclair quand elle charge, rouge quand elle est presque vide
  function battHTML() {
    const b = S.battery;
    if (!b || !b.present) return '';
    const pct = Math.max(0, Math.min(100, b.percent | 0));
    const low = pct <= 20 && !b.charging;
    const tip = `Batterie ${pct} %` + (b.charging ? ', en charge' : b.plugged ? ', chargeur branché' : '');
    const bolt = b.charging ? '<svg class="bolt" width="9" height="14" viewBox="0 0 9 14" aria-hidden="true"><path d="M5.6 0L0 8.1h3.7L3 14l6-8.3H5.3z" fill="currentColor"/></svg>' : '';
    return `<span class="batt${low ? ' low' : ''}" id="batt" title="${tip}" aria-label="${tip}"><svg width="30" height="14" viewBox="0 0 30 14" aria-hidden="true"><rect x=".75" y=".75" width="25" height="12.5" rx="3" fill="none" stroke="currentColor" stroke-width="1.5"/><rect x="27.2" y="4.5" width="2.3" height="5" rx="1" fill="currentColor"/><rect x="3" y="3" width="${(20 * pct / 100).toFixed(1)}" height="8" rx="1.4" fill="currentColor"/></svg>${bolt}<b>${pct}%</b></span>`;
  }
  async function pollBattery() {
    const b = await api('/api/battery');
    if (!b) return;
    const was = S.battery;
    S.battery = b;
    if (JSON.stringify(was) === JSON.stringify(b)) return;
    if (was.present !== b.present) { render({ keep: true }); return; }
    const el = $('#batt');
    if (el) el.outerHTML = battHTML();
  }
  const clock = () => new Date().toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' });
  const syncText = () => (S.scanning ? 'Analyse en cours…' : S.enriching > 0 ? `Récupération des infos (${S.enriching})…` : S.update.ready ? `Mise à jour ${S.update.latest} prête` : 'Bibliothèque à jour');

  function hint(a, label) { return `<span class="hint">${G(a)}${label}</span>`; }
  function footHTML() {
    let h = '';
    if (Input.mode !== 'pad') h = '';
    else if (S.modal) h = hint('confirm', 'Choisir') + hint('back', 'Fermer');
    else if (S.screen === 'home') h = hint('confirm', 'Jouer (maintenir)') + hint('x', 'Détails') + hint('y', 'Rechercher') + `<span class="hint">${G('lb')}${G('rb')} Onglets</span>`;
    else if (S.screen === 'library') h = hint('confirm', 'Jouer (maintenir)') + hint('x', 'Détails') + hint('y', 'Trier') + `<span class="hint">${G('lt')}${G('rt')} Source</span>` + hint('back', 'Retour');
    else if (S.screen === 'detail') h = hint('confirm', 'Jouer (maintenir)') + hint('x', 'Redétecter') + hint('y', 'Favori') + hint('back', 'Retour');
    else if (S.screen === 'add') h = hint('confirm', 'Choisir') + (S.add.step === 'detect' ? hint('y', 'Chercher à nouveau') : '') + hint('back', S.add.step === 'browse' && S.add.parent !== null ? 'Dossier parent' : 'Retour');
    else h = hint('confirm', 'Valider') + hint('back', 'Retour');
    if (Input.mode !== 'pad') return '';
    return `<footer class="foot">${h}<span class="grow"></span><span class="padinfo">${Input.deviceHTML()}</span></footer>`;
  }

  function emptyHTML() {
    const note = S.scanning ? '<span class="spin"></span>' : '';
    return `<div class="empty">${note}<h2>${S.scanning ? 'Analyse de ta bibliothèque…' : 'Aucun jeu pour le moment'}</h2>
      <p>${S.scanning ? 'Orbit cherche tes jeux Steam, Epic, Ubisoft, GOG, EA, Heroic et Lutris.' : S.steam_found ? 'Aucun jeu installé trouvé dans tes lanceurs. Tu peux aussi ajouter un jeu à la main.' : "Steam n'a pas été trouvé sur ce PC. Tu peux ajouter tes jeux à la main."}</p>
      <div class="btnrow"><button class="btn primary f" data-autofocus data-k="e:add" data-act="go" data-to="add">Ajouter un jeu</button><button class="btn f" data-k="e:scan" data-act="scan">Réanalyser</button></div></div>`;
  }

  // -- accueil
  function heroHTML(g) {
    return `<div class="txt"><div class="eyebrow">${esc(SRC_NAME[g.source])} · ${esc(genres(g))}</div>
      <h1 class="${g.title.length > 14 ? 'long' : ''}">${esc(g.title)}</h1>
      <p class="desc">${esc(dec(g.meta.description) || 'Pas encore de description pour ce jeu.')}</p>
      <div class="acts"><button class="btn primary glyph" tabindex="-1" data-k="hero:play" data-act="play" data-id="${esc(g.id)}">${G('confirm', 28)}Jouer</button>
      <button class="btn glyph" tabindex="-1" data-k="hero:detail" data-act="detail" data-id="${esc(g.id)}">${G('x', 28)}Détails</button></div>
      <div class="meta">${esc(metaLine(g))}</div></div>${artHTML(g)}`;
  }
  const SRC_ICON = {
  'heroic': '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3l7 3v5c0 4.4-2.9 8.2-7 10-4.1-1.8-7-5.6-7-10V6z"/><path d="M9 9v6M15 9v6M9 12h6"/></svg>',
  'lutris': '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M9.5 8v8h5"/></svg>',
  'ubisoft': '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><circle cx="12" cy="12" r="9"/><path d="M7.5 13.5c.8 2.6 3 4 5.2 3.6 2.6-.5 4-2.8 3.5-5.2-.5-2.3-2.6-3.6-4.8-3.2-1.8.3-3 1.8-2.9 3.3"/></svg>',
  'ea': '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M4 8h9M4 12h7M4 16h9M16 8l-2 8M16 10l4 6"/></svg>',
  'gog': '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="6" width="17" height="12" rx="4"/><path d="M8 12h3M9.5 10.5v3M15 10.8v2.4M17.5 10.8v2.4"/></svg>',"all": "<svg width=\"18\" height=\"18\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.9\" stroke-linejoin=\"round\"><rect x=\"3.5\" y=\"3.5\" width=\"7\" height=\"7\" rx=\"1.6\"/><rect x=\"13.5\" y=\"3.5\" width=\"7\" height=\"7\" rx=\"1.6\"/><rect x=\"3.5\" y=\"13.5\" width=\"7\" height=\"7\" rx=\"1.6\"/><rect x=\"13.5\" y=\"13.5\" width=\"7\" height=\"7\" rx=\"1.6\"/></svg>", "steam": "<svg width=\"18\" height=\"18\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.9\" stroke-linecap=\"round\"><circle cx=\"12\" cy=\"12\" r=\"9\"/><circle cx=\"15.2\" cy=\"9.6\" r=\"2.6\"/><path d=\"M3.4 10.8l5.6 2.3M9 13.1a2.2 2.2 0 1 0 1.3 2.9\"/></svg>", "epic": "<svg width=\"18\" height=\"18\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.9\" stroke-linejoin=\"round\" stroke-linecap=\"round\"><path d=\"M5 3.5h14v11.2c0 2.6-2.2 4.4-7 6-4.8-1.6-7-3.4-7-6z\"/><path d=\"M9.5 8.5h5M9.5 12h4M9.5 15.5h5M9.5 8.5v7\"/></svg>", "custom": "<svg width=\"18\" height=\"18\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.9\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><rect x=\"3.5\" y=\"3.5\" width=\"17\" height=\"17\" rx=\"3\"/><path d=\"M12 8v8M8 12h8\"/></svg>"};
  function cardHTML(g) {
    const sub = g.play_seconds >= 60 ? fmtPlay(g.play_seconds) : SRC_NAME[g.source];
    return `<button class="card f ${S.sel === g.id ? 'sel' : ''}" ${S.sel === g.id ? 'data-autofocus' : ''} data-k="card:${esc(g.id)}" data-gid="${esc(g.id)}" data-act="card" aria-label="${esc(g.title)}">${coverHTML(g)}<span class="cap">${esc(g.title)}<small>${esc(sub)}</small></span></button>`;
  }
  function rowsHTML(list) {
    const rows = [];
    const played = list.filter((x) => x.last_played > 0);
    rows.push(['Reprendre', (played.length ? played : list).slice(0, 12)]);
    const fav = list.filter((x) => x.favorite);
    if (fav.length) rows.push(['Favoris', fav]);
    SOURCES.slice(1).forEach(([k, l]) => { const l2 = list.filter((x) => x.source === k); if (l2.length) rows.push([l, l2]); });
    return rows.map(([t, l], i) => `<section class="row"><h2>${t}<small>${l.length}</small></h2><div class="carousel" data-scroll="car${i}">${l.slice(0, 24).map(cardHTML).join('')}</div></section>`).join('');
  }
  function homeHTML() {
    if (!S.games.length) return emptyHTML();
    const list = recent();
    const g = byId(S.sel) || list[0];
    S.sel = g.id;
    return `<div class="home"><div class="hero" id="hero">${heroHTML(g)}</div>
      ${rowsHTML(list)}</div>`;
  }

  // -- bibliothèque
  function panelHTML(g) {
    if (!g) return '<div class="body"><p class="desc">Aucun jeu.</p></div>';
    const f = flat(g.title);
    const pic = g.meta.art.hero
      ? `<div class="pic" style="background:${f.bg}"><img src="${artUrl(g, 'hero.jpg')}" alt="" onerror="this.remove()"></div>`
      : `<div class="pic" style="background:${f.bg}"></div>`;
    const note = g.meta.provider === 'none' ? 'Aucune correspondance trouvée. Utilise « Redétecter » dans la fiche.' : g.meta.provider ? `Informations : ${PROV_FULL[g.meta.provider] || g.meta.provider}${g.meta.confidence && g.meta.confidence < 1 ? ` · confiance ${Math.round(g.meta.confidence * 100)} %` : ''}` : S.enriching ? 'Récupération des informations…' : 'Informations à compléter.';
    return `${pic}<div class="body"><div class="eyebrow">${esc(SRC_NAME[g.source])}</div><h2>${esc(g.title)}</h2>
      <p class="desc">${esc(dec(g.meta.description))}</p>
      <button class="btn primary glyph" tabindex="-1" data-k="panel:play" data-act="play" data-id="${esc(g.id)}">${G('confirm', 28)}Jouer</button>
      <div class="chips">${(g.meta.genres || []).slice(0, 3).map((x) => `<span>${esc(x)}</span>`).join('')}</div>
      <dl class="kv"><dt>Éditeur</dt><dd>${esc(g.meta.developer || '—')}</dd><dt>Année</dt><dd>${g.meta.year || '—'}</dd><dt>Temps de jeu</dt><dd>${esc(fmtPlay(g.play_seconds))}</dd><dt>Dernière partie</dt><dd>${esc(fmtLast(g.last_played))}</dd></dl>
      <div class="note">${esc(note)}</div></div>`;
  }
  function libHTML() {
    const list = filtered();
    const cur = list.find((g) => g.id === S.sel) || list[0];
    if (cur) S.sel = cur.id;
    const counts = (k) => (k === 'all' ? S.games.length : S.games.filter((g) => g.source === k).length);
    const title = S.filter === 'all' ? 'Bibliothèque' : SOURCES.find((s) => s[0] === S.filter)[1];
    return `<div class="lib"><aside class="side"><div class="lbl">${G('lt')}Sources${G('rt')}</div>
      ${shownSources().map(([k, l]) => `<button class="src f ${S.filter === k ? 'on' : ''}" data-k="src:${k}" data-act="filter" data-v="${k}">${SRC_ICON[k]}<span>${l}</span><small>${counts(k)}</small></button>`).join('')}
      <div class="grow"></div><button class="btn f" data-k="side:add" data-act="go" data-to="add" style="width:100%;min-width:0;height:48px;font-size:16px;padding:0 16px">+&nbsp; Ajouter un jeu</button></aside>
      <section class="gridwrap"><div class="ghead"><h1>${esc(title)}</h1><span class="n">${list.length} jeux</span>
        <input class="search f" data-k="search" id="search" type="text" placeholder="Rechercher…" value="${esc(S.query)}" aria-label="Rechercher">
        <span class="sort">${G('y', 24)}Trier : ${SORT_NAME[S.sort]}<svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M2.5 4.5L6 8l3.5-3.5"/></svg></span></div>
        <div class="grid" id="grid" data-scroll="grid">${list.length ? list.map(cardHTML).join('') : '<p style="color:var(--mut2);padding:20px">Aucun jeu ne correspond.</p>'}</div></section>
      <aside class="panel" id="panel">${panelHTML(cur)}</aside></div>`;
  }

  // -- fiche
  function detailHTML() {
    const g = byId(S.detail);
    if (!g) return emptyHTML();
    const exe = g.launch.kind === 'Exe';
    return `<div class="detail" data-scroll="detail"><button class="btn glyph" tabindex="-1" data-k="d:back" data-act="back">${G('back', 28)}Retour</button>
      <div class="top2"><div style="flex:1;min-width:0"><div class="eyebrow">${esc(SRC_NAME[g.source])} · ${esc(genres(g))}</div><h1>${esc(g.title)}</h1>
        <p class="desc" style="margin-top:20px;max-width:560px;font-size:18px;line-height:1.55;color:var(--mut2)">${esc(dec(g.meta.description) || 'Pas encore de description pour ce jeu.')}</p>
        <div class="acts" style="display:flex;gap:12px;margin-top:26px"><button class="btn primary glyph f" data-autofocus data-k="d:play" data-act="play" data-id="${esc(g.id)}">${G('confirm', 28)}Jouer</button>
        <button class="btn glyph" tabindex="-1" data-k="d:fav" data-act="fav" data-id="${esc(g.id)}">${G('y', 28)}${g.favorite ? 'Retirer des favoris' : 'Favori'}</button></div></div>${artHTML(g)}</div>
      <div class="cols"><div class="card2"><h3>Lancement</h3>
        <div class="rowf"><span class="k">Temps de jeu</span><span class="v">${esc(fmtPlay(g.play_seconds))}</span></div>
        <div class="rowf"><span class="k">Dernière partie</span><span class="v">${esc(fmtLast(g.last_played))}</span></div>
        <div class="rowf"><span class="k">Dossier</span><span class="v mono">${esc(g.install_dir || '—')}</span></div>
        ${exe ? `<div class="rowf"><span class="k">Exécutable</span><span class="v mono">${esc(g.launch.path)}</span></div>
        <div class="rowf"><span class="k">Options</span><input class="f" data-k="d:args" id="args" type="text" value="${esc(g.launch.args)}" placeholder="ex. -windowed" aria-label="Options de lancement"></div>` : `<div class="rowf"><span class="k">Lancé via</span><span class="v">${LAUNCHER[g.source] || SRC_NAME[g.source] || '—'}</span></div>`}</div>
        <div class="card2"><h3>Métadonnées</h3>
        <div class="rowf"><span class="k">Genre</span><span class="v">${esc(genres(g))}</span></div>
        <div class="rowf"><span class="k">Éditeur</span><span class="v">${esc(g.meta.developer || '—')}</span></div>
        <div class="rowf"><span class="k">Année</span><span class="v">${g.meta.year || '—'}</span></div>
        <div class="rowf"><span class="k">Source</span><span class="v">${PROV_FULL[g.meta.provider] ? PROV_FULL[g.meta.provider][0].toUpperCase() + PROV_FULL[g.meta.provider].slice(1) : 'Aucune'}</span></div>
        <div class="btnrow"><button class="btn glyph" tabindex="-1" data-k="d:redetect" data-act="redetect" data-id="${esc(g.id)}">${G('x', 28)}Redétecter</button>
        <button class="btn danger f" data-k="d:remove" data-act="remove" data-id="${esc(g.id)}">Retirer de la bibliothèque</button></div></div></div></div>`;
  }

  // -- ajout
  const ICON_DIR = '<svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/></svg>';
  const ICON_EXE = '<svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="2"/><path d="M10 9l5 3-5 3z" fill="currentColor"/></svg>';
  function candRows(cands, idx) {
    const rows = cands.map((c, i) => {
      const f = flat(c.title);
      return `<button class="cand f ${i === idx ? 'on' : ''}" data-k="cand:${i}" data-act="pick" data-i="${i}"><div class="th"><div class="cover flat" style="background:${f.bg};border-radius:5px"></div></div>
        <div class="tx"><div class="tt">${esc(c.title)}</div><div class="sb">${esc([c.developer, c.year, PROV_SHORT[c.provider] || 'Wikipédia'].filter(Boolean).join(' · '))}</div></div>
        <div class="pc">${Math.round(c.score * 100)} %<small>confiance</small></div></button>`;
    });
    rows.push(`<button class="cand f ${idx === -1 ? 'on' : ''}" data-k="cand:none" data-act="pick" data-i="-1" style="min-height:64px"><div class="tx"><div class="tt" style="font-size:16px">Aucune de ces réponses</div><div class="sb">Ajouter sans métadonnées, ou corriger le titre puis chercher à nouveau</div></div></button>`);
    return rows.join('');
  }
  // -- explorateur de fichiers
  const fold = (t) => t.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  const fileDate = (ts) => (ts ? new Date(ts * 1000).toLocaleDateString('fr-FR') : '');
  function fileSize(n) {
    if (n == null) return '';
    if (n < 1024) return `${n} o`;
    const u = ['Ko', 'Mo', 'Go'];
    let i = -1;
    do { n /= 1024; i++; } while (n >= 1024 && i < 2);
    return `${n.toLocaleString('fr-FR', { maximumFractionDigits: n < 10 ? 1 : 0 })} ${u[i]}`;
  }
  function fileType(e) {
    if (e.kind === 'dir') return 'Dossier';
    const n = e.name.toLowerCase();
    if (n.endsWith('.exe') || n.endsWith('.app')) return 'Application';
    if (n.endsWith('.appimage')) return 'AppImage';
    if (n.endsWith('.sh')) return 'Script';
    return 'Programme';
  }
  function browseHTML() {
    const a = S.add;
    const nav = (k, label, glyph, on) => `<button class="nav f" data-k="fs:${k}" data-act="fs-${k}" title="${label}" aria-label="${label}" ${on ? '' : 'disabled'}>${glyph}</button>`;
    const find = fold(a.find);
    let first = true;
    const rows = a.entries.map((e, i) => {
      const hidden = find && !fold(e.name).includes(find);
      const auto = !hidden && first ? (first = false, 'data-autofocus') : '';
      return `<button class="file f ${e.kind} ${a.selected === e.path ? 'on' : ''}" ${auto} ${hidden ? 'hidden' : ''} data-k="fs:${i}" data-act="fs" data-path="${esc(e.path)}" data-kind="${e.kind}" data-name="${esc(fold(e.name))}">${e.kind === 'dir' ? ICON_DIR : ICON_EXE}<span class="nm">${esc(e.name)}</span><span class="dt">${fileDate(e.modified)}</span><span class="ty">${a.path ? fileType(e) : ''}</span><span class="sz">${e.kind === 'exe' ? fileSize(e.size) : ''}</span></button>`;
    }).join('');
    const places = [{ name: 'Ce PC', path: '' }, ...a.places].map((p, i) => `<button class="place f ${a.path === p.path ? 'on' : ''}" data-k="fs:place${i}" data-act="fs-place" data-path="${esc(p.path)}">${ICON_DIR}<span>${esc(p.name)}</span></button>`).join('');
    return `<div class="add"><h1>Ajouter un jeu</h1><p class="sub">Double-clique sur un dossier pour l'ouvrir, sur un programme pour le choisir. Tu peux aussi taper ou coller un chemin.</p>
      <div class="xbar">${nav('back', 'Précédent', '←', a.hist.length)}${nav('fwd', 'Suivant', '→', a.fwd.length)}${nav('up', 'Dossier parent', '↑', a.parent !== null)}
        <input class="inp f path" id="apath" data-k="fs:path" type="text" spellcheck="false" value="${esc(a.typed != null ? a.typed : a.path)}" placeholder="Ce PC — tape ou colle un chemin puis Entrée" aria-label="Chemin du dossier">
        <input class="inp f find" id="afind" data-k="fs:find" type="text" spellcheck="false" value="${esc(a.find)}" placeholder="Rechercher dans ce dossier" aria-label="Rechercher dans ce dossier"></div>
      <div class="xmain"><nav class="places" data-scroll="places">${places}</nav>
        <div class="xlist"><div class="xhead"><span class="nm">Nom</span><span class="dt">Modifié le</span><span class="ty">Type</span><span class="sz">Taille</span></div>
          <div class="files" data-scroll="files">${a.loading ? '<span class="spin"></span>' : rows || '<p class="empty">Aucun dossier ni programme ici.</p>'}</div></div></div></div>`;
  }
  // Un clic sélectionne sans redessiner (sinon le deuxième clic du double-clic serait perdu)
  function selectRow(el) {
    S.add.selected = el.dataset.path;
    el.parentElement.querySelectorAll('.file.on').forEach((n) => n.classList.remove('on'));
    el.classList.add('on');
  }
  function filterRows(text) {
    S.add.find = text;
    const find = fold(text);
    document.querySelectorAll('.files .file').forEach((n) => { n.hidden = !!find && !n.dataset.name.includes(find); });
  }
  function openParent() { if (S.add.parent !== null) browse(S.add.parent); }
  function historyStep(dir) {
    const a = S.add;
    const from = dir < 0 ? a.hist : a.fwd;
    if (from.length) browse(from[from.length - 1], dir < 0 ? 'back' : 'fwd');
  }

  function addHTML() {
    const a = S.add;
    if (a.step === 'browse') return browseHTML();
    const sel = a.idx >= 0 ? a.cands[a.idx] : null;
    const f = flat(sel ? sel.title : a.title);
    return `<div class="add"><h1>Ajouter un jeu</h1><p class="sub">Vérifie le titre et choisis la bonne correspondance.</p>
      <div class="detect"><div class="l"><div class="lab">Exécutable</div><div class="mono">${esc(a.file)}</div>
        <div class="lab">Titre recherché</div><input class="inp f" data-autofocus data-k="a:title" id="atitle" type="text" value="${esc(a.title)}" aria-label="Titre recherché">
        <div class="lab">Options de lancement (facultatif)</div><input class="inp f" data-k="a:args" id="aargs" type="text" value="${esc(a.args)}" placeholder="ex. -windowed" aria-label="Options de lancement">
        <div class="btnrow" style="margin-top:20px"><button class="btn glyph" tabindex="-1" data-k="a:search" data-act="research">${G('y', 28)}Chercher à nouveau</button></div></div>
        <div class="r"><div class="lab">Correspondances trouvées <span style="float:right;text-transform:none;letter-spacing:0">Steam · GOG · Wikipédia</span></div><div style="margin-top:10px">${a.busy && !a.cands.length ? '<span class="spin"></span>' : candRows(a.cands, a.idx)}</div></div></div>
      <div class="bar"><span class="grow" style="flex:1;color:var(--mut)">${a.busy ? 'Recherche en cours…' : ''}</span><button class="btn glyph" tabindex="-1" data-k="a:cancel" data-act="cancel-add">${G('back', 28)}Annuler</button>
        <button class="btn primary glyph f" data-k="a:ok" data-act="do-add">${G('confirm', 28)}Ajouter à la bibliothèque</button></div></div>`;
  }

  // -- réglages
  function updateStatus() {
    const u = S.update;
    if (S.update_checking) return 'Recherche en cours…';
    if (u.error) return u.error;
    if (u.ready) return `Version ${u.latest} téléchargée : elle s'installera au prochain lancement`;
    if (u.available) return `Version ${u.latest} disponible`;
    return u.checked_at ? 'Tu as la dernière version' : '';
  }
  // Liste des raccourcis : le seul endroit où les touches du clavier sont montrées
  function shortcutsHTML() {
    const k = (t) => `<span class="key">${t}</span>`;
    const pg = (a) => Input.padGlyph(a, 26);
    const group = (title, items) => `<div class="kgrp"><h2>${title}</h2>${items.map(([keys, text]) => `<div class="krow"><span class="kk">${keys}</span><span>${text}</span></div>`).join('')}</div>`;
    return `<div class="keys">`
      + group('Clavier', [
        [k('←') + k('↑') + k('↓') + k('→'), 'Se déplacer'],
        [k('Entrée'), 'Jouer (maintenir 1 seconde) ou valider'],
        [k('Échap') + k('⌫'), 'Retour'],
        [k('X'), 'Détails, redétecter'],
        [k('Y'), 'Rechercher, trier, favori'],
        [k('Q') + k('E'), 'Onglet précédent, suivant'],
        [k('Pg↑') + k('Pg↓'), 'Source précédente, suivante (Bibliothèque)'],
        [k('F11') + k('M'), 'Plein écran'],
      ])
      + group('Souris', [
        [k('Survol'), 'Sélectionner un jeu'],
        [k('Clic'), 'Ouvrir la fiche du jeu'],
        [k('Clic maintenu'), 'Sur « Jouer » : lancer le jeu (1 seconde)'],
        [k('Molette'), 'Faire défiler une rangée ou une liste'],
        [k('Bouton précédent'), 'Retour'],
      ])
      + group(`Manette ${esc(Input.padName())}`, [
        [k('Croix') + k('Stick'), 'Se déplacer'],
        [pg('confirm'), 'Jouer (maintenir 1 seconde) ou valider'],
        [pg('back'), 'Retour'],
        [pg('x'), 'Détails, redétecter'],
        [pg('y'), 'Rechercher, trier, favori'],
        [pg('lb') + pg('rb'), 'Onglet précédent, suivant'],
        [pg('lt') + pg('rt'), 'Source précédente, suivante (Bibliothèque)'],
        [pg('menu'), 'Plein écran'],
      ])
      + `</div>`;
  }
  function settingsHTML() {
    const u = S.update;
    const display = [
      `<button class="setrow f" data-k="s:fs" data-autofocus data-act="fullscreen">Plein écran${sw(S.settings.fullscreen)}</button>`,
      `<button class="setrow f" data-k="s:sounds" data-act="sounds">Sons de l'interface${sw(S.settings.sounds)}</button>`,
      `<button class="setrow f" data-k="s:splash" data-act="splash">Animation d'ouverture${sw(S.settings.splash !== false)}</button>`,
      `<button class="setrow f" data-k="s:keys" data-act="keys">Afficher les raccourcis${sw(S.showKeys !== false)}</button>`,
    ];
    const updates = [
      `<button class="setrow f" data-k="s:auto" data-act="autoupdate">Mises à jour automatiques${sw(S.settings.auto_update)}</button>`,
      `<button class="setrow f" data-k="s:upd" data-act="update-check">Rechercher des mises à jour<span class="d">${esc(updateStatus())}</span></button>`,
    ];
    if (u.ready) updates.push(`<button class="setrow f" data-k="s:apply" data-act="update-apply">Redémarrer et installer la version ${esc(u.latest)}</button>`);
    else if (u.available && !u.can_self_update) updates.push(`<button class="setrow f" data-k="s:dl" data-act="update-open">Télécharger la version ${esc(u.latest)}</button>`);
    const lib = [
      `<button class="setrow f" data-k="s:scan" data-act="scan">Réanalyser la bibliothèque<span class="d">${S.scanning ? 'En cours…' : ''}</span></button>`,
      `<div class="setrow info">Steam<span class="d ${S.steam_found ? 'ok' : ''}">${S.steam_found ? 'détecté' : 'introuvable'}</span></div>`,
      `<div class="setrow info">Epic Games<span class="d ${S.epic_found ? 'ok' : ''}">${S.epic_found ? 'détecté' : 'introuvable'}</span></div>`,
      `<div class="setrow info">Ubisoft Connect<span class="d ${S.ubisoft_found ? 'ok' : ''}">${S.ubisoft_found ? 'détecté' : 'introuvable'}</span></div>`,
      `<div class="setrow info">GOG Galaxy<span class="d ${S.gog_found ? 'ok' : ''}">${S.gog_found ? 'détecté' : 'introuvable'}</span></div>`,
      `<div class="setrow info">EA app<span class="d ${S.ea_found ? 'ok' : ''}">${S.ea_found ? 'détecté' : 'introuvable'}</span></div>`,
      ...(S.heroic_found ? ['<div class="setrow info">Heroic<span class="d ok">détecté</span></div>'] : []),
      ...(S.lutris_found ? ['<div class="setrow info">Lutris<span class="d ok">détecté</span></div>'] : []),
    ];
    // IGDB : facultatif, avec les identifiants de l'utilisateur (le secret n'est jamais renvoyé à l'écran)
    const f = S.igdbForm;
    const igdb = S.igdb.configured
      ? [`<div class="setrow info">Identifiants enregistrés<span class="d ok">actif</span></div>`,
        `<button class="setrow f" data-k="s:igdb-x" data-act="igdb-remove">Retirer mes identifiants</button>`]
      : [`<p class="about sgnote">Une source de jaquettes en plus, avec ton propre compte. Crée une application sur dev.twitch.tv/console/apps, puis colle ses deux identifiants.</p>`,
        `<input class="inp f igdb" data-k="s:igdb-id" id="igdb-id" type="text" value="${esc(f.id)}" placeholder="Client ID" aria-label="Client ID" autocomplete="off" spellcheck="false">`,
        `<input class="inp f igdb" data-k="s:igdb-secret" id="igdb-secret" type="password" value="${esc(f.secret)}" placeholder="Client Secret" aria-label="Client Secret" autocomplete="off">`,
        `<button class="setrow f" data-k="s:igdb-ok" data-act="igdb-save">Enregistrer<span class="d">${f.busy ? 'Vérification…' : ''}</span></button>`];
    const grp = (t, l) => `<div class="sgrp"><h2>${t}</h2>${l.join('')}</div>`;
    const right = (S.showKeys !== false ? shortcutsHTML() : '')
      + `<p class="about">Orbit ${esc(u.current)} · informations des jeux : magasin Steam, catalogue GOG, Lutris et Wikipédia, sans compte ni clé${S.igdb.configured ? ', et IGDB avec tes identifiants' : ''}.<br>Rien n'est modifié dans tes jeux : Orbit lit seulement les dossiers et le registre de tes lanceurs.</p>`;
    return `<div class="settings" data-scroll="settings"><h1>Réglages</h1>
      <div class="scols"><div class="scol">${grp('Affichage', display)}${grp('Mises à jour', updates)}${grp('Bibliothèque', lib)}${grp('IGDB (facultatif)', igdb)}<div class="sgrp"><button class="setrow f quit" data-k="s:quit" data-act="quit">Quitter Orbit</button></div></div>
      <div class="scol right">${right}</div></div></div>`;
  }

  // -- fenêtres
  function modalHTML() {
    const m = S.modal;
    if (!m) return '';
    if (m.type === 'update') {
      const u = S.update;
      const auto = S.settings.auto_update;
      const head = `<div class="dlg upd"><span class="ico">${ICON_DL}</span><h2>Mise à jour disponible</h2>
        <p class="vers"><span>${esc(u.current)}</span><i>→</i><b>${esc(u.latest)}</b></p>`;
      if (m.busy) return `${head}<p class="wait">${u.ready ? 'Redémarrage…' : 'Téléchargement…'}</p><div class="prog"><i></i></div><button class="btn f" data-autofocus data-k="u:no" data-act="update-later">Installer au prochain lancement</button></div>`;
      const toggle = u.can_self_update ? `<button class="setrow f" data-k="u:auto" data-act="autoupdate">Mises à jour automatiques${sw(auto)}</button>` : '';
      const never = auto && u.can_self_update ? '' : '<button class="quiet f" data-k="u:skip" data-act="update-skip">Ne plus demander pour cette version</button>';
      return `${head}<button class="btn primary f" data-autofocus data-k="u:yes" data-act="update-now">${u.can_self_update ? 'Mettre à jour' : 'Ouvrir la page de téléchargement'}</button><button class="btn f" data-k="u:no" data-act="update-later">Plus tard</button>${toggle}${never}</div>`;
    }
    if (m.type === 'confirm') {
      return `<div class="dlg small"><h2>${esc(m.title)}</h2><p>${esc(m.text)}</p><div class="btnrow" style="margin-top:22px"><button class="btn f" data-autofocus data-k="m:no" data-act="m-no">${G('back', 28)}Annuler</button><button class="btn danger f" data-k="m:yes" data-act="m-yes">${G('confirm', 28)}Confirmer</button></div></div>`;
    }
    return `<div class="dlg"><h2>Redétecter « ${esc(m.title)} »</h2><div class="qrow"><input class="inp f" data-autofocus data-k="m:q" id="mq" type="text" value="${esc(m.query)}" aria-label="Titre"><button class="btn glyph" tabindex="-1" data-k="m:go" data-act="m-search">${G('x', 28)}Chercher</button></div>
      <div class="scroll">${m.loading ? '<span class="spin"></span>' : m.cands.length ? candRows(m.cands, m.idx) : '<p>Aucun résultat. Change le titre et cherche à nouveau.</p>'}</div></div>`;
  }

  // ---------------------------------------------------------------- rendu

  function screenHTML() {
    switch (S.screen) {
      case 'home': return homeHTML();
      case 'library': return libHTML();
      case 'detail': return detailHTML();
      case 'add': return addHTML();
      default: return settingsHTML();
    }
  }

  function scale() {
    const z = window.innerHeight / 980;
    document.documentElement.style.zoom = z;
    $('#app').style.width = window.innerWidth / z + 'px';
  }

  function render(opts) {
    const app = $('#app');
    const key = !(opts && opts.fresh) && document.activeElement && document.activeElement.dataset ? document.activeElement.dataset.k : null;
    const scrolls = {};
    app.querySelectorAll('[data-scroll]').forEach((el) => { scrolls[el.dataset.scroll] = [el.scrollLeft, el.scrollTop]; });
    const shown = $('#toast.show'); // un message affiché ne disparaît pas quand l'écran se redessine
    app.innerHTML = `${topHTML()}${bannerHTML()}<main id="screen">${screenHTML()}</main>${footHTML()}<div id="modal" class="${S.modal ? (S.modal.seen ? 'show still' : 'show') : ''}">${modalHTML()}</div><div id="toast"></div>`;
    if (shown) $('#toast').replaceWith(shown);
    if (S.modal) S.modal.seen = true;
    restoreHold();
    if (S._shown !== S.screen) { // on n'anime qu'un changement d'écran, pas chaque rafraîchissement
      S._shown = S.screen;
      const sc = $('#screen');
      sc.classList.add('enter');
      sc.querySelectorAll('.card').forEach((c, i) => c.style.setProperty('--i', Math.min(i, 16)));
    }
    app.querySelectorAll('[data-scroll]').forEach((el) => {
      const s = scrolls[el.dataset.scroll];
      if (s) { el.style.scrollBehavior = 'auto'; el.scrollLeft = s[0]; el.scrollTop = s[1]; el.style.scrollBehavior = ''; }
    });
    const scope = S.modal ? $('#modal') : app;
    let el = key && scope.querySelector(`[data-k="${CSS.escape(key)}"]`);
    if (opts && opts.focus) el = scope.querySelector(`[data-k="${CSS.escape(opts.focus)}"]`) || el;
    if (el) Input.focusEl(el);
    else if (!(opts && opts.keep) || !document.activeElement || document.activeElement === document.body) Input.focusFirst(S.modal ? null : undefined);
  }

  function signature() {
    return JSON.stringify([S.scanning, S.enriching, S.update, S.update_checking, S.games.map((g) => [g.id, g.title, g.favorite, g.last_played, g.play_seconds, g.meta.provider, g.meta.provider_id, g.meta.art])]);
  }
  async function saveIgdb() {
    const f = S.igdbForm;
    if (f.busy) return;
    if (!f.id.trim() || !f.secret.trim()) { toast('Il faut le Client ID et le Client Secret'); return; }
    f.busy = true; render({ keep: true });
    const r = await api('/api/igdb', { client_id: f.id, client_secret: f.secret });
    f.busy = false;
    if (!r) { render({ keep: true }); return; }
    S.igdbForm = { id: '', secret: '', busy: false };
    toast('IGDB activé');
    await refresh(true);
    pollUntilIdle();
  }
  async function refresh(force) {
    const before = signature();
    const st = await api('/api/state');
    if (!st) return;
    Sound.enabled = st.settings.sounds !== false;
    Object.assign(S, { games: st.games, scanning: st.scanning, enriching: st.enriching, update: st.update, update_checking: st.update_checking, settings: st.settings, steam_found: st.steam_found, epic_found: st.epic_found, ubisoft_found: st.ubisoft_found, gog_found: st.gog_found, ea_found: st.ea_found, heroic_found: st.heroic_found, lutris_found: st.lutris_found, igdb: st.igdb || S.igdb });
    if (force || before !== signature()) {
      // On ne remplace pas ce que l'utilisateur est en train de taper
      const typing = document.activeElement && document.activeElement.tagName === 'INPUT';
      if (!typing) render({ keep: true });
    }
  }

  // ---------------------------------------------------------------- actions

  function go(to, silent) {
    if (to !== S.screen && !silent) Sound.play('tab');
    if (to === 'detail') { S.prev = S.screen === 'detail' ? S.prev : S.screen; }
    S.screen = to;
    S.modal = null;
    if (to === 'add') { S.add = newAdd(); browse('', 'start'); }
    render({ fresh: true });
  }
  function openDetail(id) {
    if (!byId(id)) return;
    Sound.play('open');
    S.prev = S.screen === 'detail' ? S.prev : S.screen;
    S.detail = id;
    S.screen = 'detail';
    render({ fresh: true });
  }
  function back() {
    if (S.modal || S.screen !== 'home') Sound.play('back');
    if (S.modal) { if (S.modal.type === 'update') closeUpdateDialog(); else { S.modal = null; render({ keep: true }); } return; }
    if (S.screen === 'detail') { S.screen = S.prev || 'home'; render({ fresh: true, focus: 'card:' + S.detail }); return; }
    if (S.screen === 'add' && S.add.step === 'detect') { S.add.step = 'browse'; render(); return; }
    if (S.screen === 'add' && S.add.parent !== null) { openParent(); return; }
    if (S.screen !== 'home') go('home', true);
  }
  // Lancer un jeu demande de maintenir la validation 1 seconde (barre de chargement), pour éviter les lancements par erreur
  const HOLD_MS = 1000;
  let hold = null;
  let lastHoldEnd = 0;
  function holdTargetId(el) {
    if (!el || !el.dataset) return null;
    if (el.dataset.act === 'play') return el.dataset.id;
    if (el.dataset.act === 'card') return el.dataset.gid;
    return null;
  }
  function attachBar(el, elapsed) {
    const cover = el.classList.contains('card') ? el.querySelector('.cover') : null;
    const fx = document.createElement('i');
    fx.className = 'holdfx ' + (cover ? 'oncard' : 'onbtn');
    fx.innerHTML = `<svg class="holdring" viewBox="0 0 64 64"><circle class="trk" cx="32" cy="32" r="28"/><circle class="arc" cx="32" cy="32" r="28" pathLength="100" style="animation-delay:-${elapsed}ms"/></svg>`;
    (cover || el).appendChild(fx);
    return fx;
  }
  function startHold(el, id) {
    if (hold) return;
    el.classList.add('holding');
    hold = { id, el, key: el.dataset.k, t0: Date.now(), bar: attachBar(el, 0), timer: null };
    Sound.holdStart(HOLD_MS);
    hold.timer = setTimeout(() => { const h = hold; endHold(); lastHoldEnd = Date.now(); Sound.play('launch'); play(h.id); }, HOLD_MS);
  }
  function endHold() {
    if (!hold) return;
    clearTimeout(hold.timer);
    hold.bar.remove();
    hold.el.classList.remove('holding');
    hold = null;
    Sound.holdStop();
  }
  // L'écran peut être redessiné pendant qu'on maintient : la barre reprend où elle en était
  function restoreHold() {
    if (!hold) return;
    const el = [...document.querySelectorAll('[data-k]')].find((n) => n.dataset.k === hold.key);
    if (!el) { endHold(); return; }
    hold.el = el;
    el.classList.add('holding');
    hold.bar = attachBar(el, Date.now() - hold.t0);
  }
  Input.onRelease = () => endHold();
  window.addEventListener('blur', endHold);

  async function play(id) {
    const g = byId(id);
    if (!g) return;
    toast(`Lancement de ${g.title}…`, 5000);
    const r = await api('/api/launch', { id });
    if (r) setTimeout(() => refresh(), 1500);
  }
  async function browse(path, how) {
    const a = S.add;
    const r = await api('/api/fs?path=' + encodeURIComponent(path));
    if (!r || S.add !== a) return; // chemin refusé (le message s'affiche) ou écran quitté entre-temps
    if (r.file) { a.typed = null; inspect(r.file); return; }
    if (how === 'back') { a.hist.pop(); a.fwd.push(a.path); }
    else if (how === 'fwd') { a.fwd.pop(); a.hist.push(a.path); }
    else if (how !== 'start' && r.path !== a.path) { a.hist.push(a.path); a.fwd = []; }
    const from = a.path;
    Object.assign(a, { path: r.path, parent: r.parent, entries: r.entries, places: r.places, loading: false, typed: null, find: '', selected: '' });
    if (S.screen === 'add' && a.step === 'browse') {
      // En remontant, on retombe sur le dossier d'où l'on vient
      const i = a.entries.findIndex((e) => e.path === from);
      if (i >= 0) a.selected = from;
      render({ fresh: true, focus: i >= 0 ? 'fs:' + i : undefined });
    }
  }
  async function inspect(path) {
    S.add.step = 'detect'; S.add.file = path; S.add.busy = true; S.add.cands = []; S.add.idx = -1;
    S.add.title = '';
    render();
    const r = await api('/api/inspect', { path });
    S.add.busy = false;
    if (!r) { S.add.step = 'browse'; render(); return; }
    S.add.title = r.title; S.add.cands = r.candidates;
    S.add.idx = r.candidates.length && r.candidates[0].score >= 0.6 ? 0 : -1;
    if (S.screen === 'add') render({ focus: 'a:ok' });
  }
  async function research() {
    const title = ($('#atitle') || {}).value || S.add.title;
    S.add.title = title; S.add.args = ($('#aargs') || {}).value || '';
    S.add.busy = true; S.add.cands = []; render({ keep: true });
    const r = await api('/api/search', { title });
    S.add.busy = false;
    if (r) { S.add.cands = r.candidates; S.add.idx = r.candidates.length && r.candidates[0].score >= 0.6 ? 0 : -1; }
    render({ focus: 'a:ok' });
  }
  async function doAdd() {
    const a = S.add;
    a.title = ($('#atitle') || {}).value || a.title;
    a.args = ($('#aargs') || {}).value || '';
    toast('Ajout en cours…', 8000);
    const r = await api('/api/add', { path: a.file, title: a.title, args: a.args, candidate: a.idx >= 0 ? a.cands[a.idx] : null });
    if (!r) return;
    toast(`« ${r.title} » ajouté`);
    await refresh(true);
    S.sel = r.id; S.filter = 'all'; S.query = '';
    S.screen = 'library';
    render({ focus: 'card:' + r.id });
  }
  async function redetect(id) {
    const g = byId(id);
    if (!g) return;
    S.modal = { type: 'cands', id, title: g.title, query: g.title, cands: [], idx: -1, loading: true };
    render();
    const r = await api('/api/search', { title: g.title });
    if (S.modal && S.modal.id === id) { S.modal.loading = false; S.modal.cands = r ? r.candidates : []; render({ focus: S.modal.cands.length ? 'cand:0' : 'm:q' }); }
  }
  async function modalSearch() {
    const q = ($('#mq') || {}).value || S.modal.query;
    S.modal.query = q; S.modal.loading = true; render({ keep: true });
    const r = await api('/api/search', { title: q });
    if (!S.modal) return;
    S.modal.loading = false; S.modal.cands = r ? r.candidates : []; render({ focus: S.modal.cands.length ? 'cand:0' : 'm:q' });
  }
  async function modalPick(i) {
    const m = S.modal;
    if (!m) return;
    if (i < 0) { S.modal = null; render(); return; }
    toast('Récupération des informations…', 8000);
    const r = await api('/api/apply', { id: m.id, candidate: m.cands[i] });
    S.modal = null;
    if (r) { await refresh(true); toast('Informations mises à jour'); } else render();
  }

  document.addEventListener('click', (e) => {
    const el = e.target.closest('[data-act]');
    if (!el) return;
    const d = el.dataset;
    if (!['play', 'back', 'go', 'card', 'detail', 'fullscreen', 'sounds', 'splash', 'autoupdate'].includes(d.act)) Sound.play('confirm');
    switch (d.act) {
      case 'go': go(d.to); break;
      case 'back': back(); break;
      case 'play': // un simple clic ne lance pas : il faut maintenir
        if (Date.now() - lastHoldEnd > 700) { Sound.play('denied'); toast('Maintiens le bouton 1 seconde pour lancer le jeu'); }
        break;
      case 'detail': openDetail(d.id); break;
      case 'card': {
        const same = S.sel === d.gid;
        S.sel = d.gid; updateSelection();
        if (e.detail > 0) openDetail(d.gid); // clic de souris : ouvre la fiche (on y lance le jeu en maintenant « Jouer »)
        break;
      }
      case 'fav': api('/api/favorite', { id: d.id }).then(() => refresh(true)); break;
      case 'scan': api('/api/scan', {}).then(() => { S.scanning = true; render({ keep: true }); pollUntilIdle(); }); break;
      case 'filter': S.filter = d.v; S.sel = null; render({ focus: 'src:' + d.v }); break;
      case 'fs': // à la souris : un clic sélectionne, un double-clic ouvre ; clavier et manette ouvrent directement
        if (e.detail === 1) selectRow(el);
        else if (e.detail === 0 || e.detail === 2) { if (d.kind === 'exe') inspect(d.path); else browse(d.path); }
        break;
      case 'fs-place': browse(d.path); break;
      case 'fs-up': openParent(); break;
      case 'fs-back': historyStep(-1); break;
      case 'fs-fwd': historyStep(1); break;
      case 'pick': {
        const i = +d.i;
        if (S.modal) modalPick(i); else { S.add.idx = i; render({ focus: 'cand:' + (i < 0 ? 'none' : i) }); }
        break;
      }
      case 'research': research(); break;
      case 'cancel-add': S.add.step = 'browse'; render(); break;
      case 'do-add': doAdd(); break;
      case 'redetect': redetect(d.id); break;
      case 'remove': S.modal = { type: 'confirm', title: 'Retirer ce jeu ?', text: "Il disparaît de la bibliothèque d'Orbit. Les fichiers du jeu ne sont pas touchés.", id: d.id }; render(); break;
      case 'm-no': S.modal = null; render({ keep: true }); break;
      case 'igdb-save': saveIgdb(); break;
      case 'igdb-remove': S.modal = { type: 'confirm', title: 'Retirer les identifiants IGDB ?', text: 'Les informations déjà récupérées restent. Le Client Secret sera à coller de nouveau pour réactiver IGDB.', igdb: true }; render(); break;
      case 'm-yes': if (S.modal.igdb) { S.modal = null; api('/api/igdb', { client_id: '', client_secret: '' }).then(() => refresh(true)); break; } { const id = S.modal.id; S.modal = null; api('/api/remove', { id }).then(() => { S.screen = 'library'; S.sel = null; refresh(true); }); break; }
      case 'm-search': modalSearch(); break;
      case 'fullscreen': Sound.play(S.settings.fullscreen ? 'off' : 'on'); toggleFullscreen(); break;
      case 'sounds': S.settings.sounds = !S.settings.sounds; Sound.enabled = S.settings.sounds; Sound.play(S.settings.sounds ? 'on' : 'off'); api('/api/sounds', { on: S.settings.sounds }); render({ keep: true }); break;
      case 'splash': S.settings.splash = S.settings.splash === false; Sound.play(S.settings.splash ? 'on' : 'off'); api('/api/splash', { on: S.settings.splash }); render({ keep: true }); break;
      case 'keys': S.showKeys = !(S.showKeys !== false); Sound.play(S.showKeys ? 'on' : 'off'); render({ keep: true }); break;
      case 'quit': api('/api/quit', {}); break;
      case 'autoupdate': Sound.play(S.settings.auto_update ? 'off' : 'on'); S.settings.auto_update = !S.settings.auto_update; api('/api/autoupdate', { on: S.settings.auto_update }); render({ keep: true }); break;
      case 'update-check': S.update_checking = true; render({ keep: true }); api('/api/update/check', {}).then(() => pollUntilIdle()); break;
      case 'update-apply': api('/api/update/apply', {}).then((r) => { if (!r || !r.ok) toast("Impossible d'installer la mise à jour maintenant"); }); break;
      case 'update-open': api('/api/update/open', {}); break;
      case 'update-now': installUpdate(); break;
      case 'update-later': closeUpdateDialog(); break;
      case 'update-skip': S.settings.skip_version = S.update.latest; api('/api/update/skip', { version: S.update.latest }); S.modal = null; render({ keep: true }); break;
      case 'banner-go': if (S.update.can_self_update && !S.update.ready) openUpdateDialog(); else installUpdate(); break;
      case 'banner-close': S.banner = false; render({ keep: true }); break;
    }
  });
  // Souris : survoler un élément le met en avant (comme le clavier), la molette fait défiler les rangées
  let lastMouse = { x: -1, y: -1 };
  document.addEventListener('mousemove', (e) => {
    if (e.clientX === lastMouse.x && e.clientY === lastMouse.y) return; // pas un vrai mouvement (le contenu a défilé)
    lastMouse = { x: e.clientX, y: e.clientY };
    const el = e.target.closest && e.target.closest('.f');
    if (!el || el.tagName === 'INPUT' || el === document.activeElement) return;
    const a = document.activeElement;
    if (a && a.tagName === 'INPUT') return; // on ne coupe pas une saisie en cours
    el.focus({ preventScroll: true });
    Sound.play('hover');
  });
  document.addEventListener('wheel', (e) => {
    const row = e.target.closest && e.target.closest('.carousel');
    if (!row || Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
    // Quand l'accueil déborde (plusieurs rangées), la molette le fait défiler ; la rangée se fait avec Maj + molette
    // ou le pavé tactile. Sinon (une seule rangée), la molette fait défiler la rangée.
    const home = row.closest('.home');
    if (home && home.scrollHeight > home.clientHeight + 1) return;
    e.preventDefault();
    row.scrollLeft += e.deltaY;
  }, { passive: false });
  // Bouton « précédent » de la souris, et pas de menu contextuel du navigateur
  document.addEventListener('mouseup', (e) => { if (e.button === 3) { e.preventDefault(); back(); } });
  document.addEventListener('contextmenu', (e) => { if (!(e.target.tagName === 'INPUT')) e.preventDefault(); });
  document.addEventListener('input', (e) => {
    if (e.target.id === 'search') { S.query = e.target.value; refreshGrid(); }
    if (e.target.id === 'igdb-id') S.igdbForm.id = e.target.value;
    if (e.target.id === 'igdb-secret') S.igdbForm.secret = e.target.value;
    if (e.target.id === 'args' && S.detail) { clearTimeout(S._argsT); S._argsT = setTimeout(() => api('/api/edit', { id: S.detail, args: e.target.value }), 500); }
  });
  document.addEventListener('mousedown', (e) => {
    const el = e.button === 0 && e.target.closest && e.target.closest('[data-act="play"]');
    if (el) startHold(el, el.dataset.id);
  });
  document.addEventListener('mouseup', () => endHold());
  document.addEventListener('mouseout', (e) => { if (hold && !hold.el.contains(e.relatedTarget)) endHold(); });
  document.addEventListener('focusin', (e) => {
    if (hold && !hold.el.contains(e.target)) endHold();
    const c = e.target.closest && e.target.closest('[data-gid]');
    if (c && S.sel !== c.dataset.gid) { S.sel = c.dataset.gid; updateSelection(); }
  });
  window.addEventListener('error', (e) => { if (e.target && e.target.tagName === 'IMG') e.target.remove(); }, true);

  function updateSelection() {
    const g = byId(S.sel);
    if (!g) return;
    document.querySelectorAll('.card.sel').forEach((c) => c.classList.remove('sel'));
    document.querySelectorAll('.card').forEach((c) => { if (c.dataset.gid === S.sel) c.classList.add('sel'); });
    if (S.screen === 'home') { const h = $('#hero'); if (h) { h.innerHTML = heroHTML(g); pulse(h); } }
    else if (S.screen === 'library') { const p = $('#panel'); if (p) { p.innerHTML = panelHTML(g); pulse(p); } }
  }
  // Rejoue la petite animation de changement de jeu
  function pulse(el) { el.classList.remove('swap'); void el.offsetWidth; el.classList.add('swap'); }
  function refreshGrid() {
    const list = filtered();
    const grid = $('#grid');
    if (!grid) return;
    grid.innerHTML = list.length ? list.map(cardHTML).join('') : '<p style="color:var(--mut2);padding:20px">Aucun jeu ne correspond.</p>';
    const n = $('.ghead .n'); if (n) n.textContent = `${list.length} jeux`;
    const cur = list.find((g) => g.id === S.sel) || list[0];
    const p = $('#panel'); if (p) p.innerHTML = panelHTML(cur);
  }

  async function toggleFullscreen() {
    const on = !S.settings.fullscreen;
    S.settings.fullscreen = on;
    await api('/api/fullscreen', { on });
    render({ keep: true });
  }

  // Actions des boutons de la manette qui dépendent de l'écran
  Input.onAction = function (a) {
    if (a === 'fullscreen' || a === 'menu') { toggleFullscreen(); return true; }
    const active = document.activeElement;
    const typing = active && active.tagName === 'INPUT';
    if (a === 'back') { if (typing) active.blur(); back(); return true; }
    if (a === 'input-enter') {
      if (active.id === 'atitle') research();
      else if (active.id === 'apath') { const v = active.value; active.blur(); browse(v); }
      else if (active.id === 'afind') { const row = document.querySelector('.files .file:not([hidden])'); if (row) Input.focusEl(row); }
      else if (active.id === 'mq') modalSearch();
      else if (active.id === 'igdb-id' || active.id === 'igdb-secret') saveIgdb();
      else active.blur();
      return true;
    }
    if (S.modal) {
      if (a === 'x' && S.modal.type === 'cands') { modalSearch(); return true; }
      return false;
    }
    const gid = active && active.dataset ? active.dataset.gid : null;
    if (a === 'lb' || a === 'rb') {
      const order = ['home', 'library', 'add', 'settings'];
      const cur = S.screen === 'detail' ? 'library' : S.screen;
      const n = order[(order.indexOf(cur) + (a === 'rb' ? 1 : order.length - 1)) % order.length];
      go(n);
      return true;
    }
    if (a === 'x') {
      if (gid) { openDetail(gid); return true; }
      if (S.screen === 'detail') { redetect(S.detail); return true; }
      if (S.screen === 'home' && S.sel) { openDetail(S.sel); return true; }
      return false;
    }
    if (a === 'y') {
      if (S.screen === 'home') { go('library'); setTimeout(() => $('#search') && Input.focusEl($('#search')), 30); return true; }
      if (S.screen === 'library') { S.sort = { recent: 'az', az: 'time', time: 'recent' }[S.sort]; render({ keep: true }); return true; }
      if (S.screen === 'detail') { api('/api/favorite', { id: S.detail }).then(() => refresh(true)); return true; }
      if (S.screen === 'add' && S.add.step === 'detect') { research(); return true; }
      return false;
    }
    if (a === 'lt' || a === 'rt') {
      if (S.screen === 'library') {
        const ks = shownSources().map((s) => s[0]);
        S.filter = ks[(ks.indexOf(S.filter) + (a === 'rt' ? 1 : ks.length - 1)) % ks.length];
        S.sel = null; render({ keep: true });
        return true;
      }
      return false;
    }
    if (a === 'confirm') {
      const id = holdTargetId(active); // maintenir la validation sur une jaquette ou sur « Jouer » lance le jeu
      if (id) { startHold(active, id); return true; }
    }
    return false;
  };
  Input.onPadChange = () => { syncMode(); render({ keep: true }); };
  document.addEventListener('input', (e) => {
    if (e.target.id === 'afind') filterRows(e.target.value);
    else if (e.target.id === 'apath') S.add.typed = e.target.value;
  });
  // Raccourcis de l'explorateur : Ctrl+L (barre de chemin), Alt+flèches, boutons latéraux de la souris
  const browsing = () => S.screen === 'add' && S.add.step === 'browse' && !S.modal;
  document.addEventListener('keydown', (e) => {
    if (!browsing()) return;
    if (e.ctrlKey && e.key.toLowerCase() === 'l') { e.preventDefault(); $('#apath').focus(); $('#apath').select(); }
    else if (e.altKey && e.key === 'ArrowLeft') { e.preventDefault(); historyStep(-1); }
    else if (e.altKey && e.key === 'ArrowRight') { e.preventDefault(); historyStep(1); }
    else if (e.altKey && e.key === 'ArrowUp') { e.preventDefault(); openParent(); }
  });
  document.addEventListener('mouseup', (e) => {
    if (!browsing() || (e.button !== 3 && e.button !== 4)) return;
    e.preventDefault();
    historyStep(e.button === 3 ? -1 : 1);
  });
  syncMode();

  // ---------------------------------------------------------------- démarrage

  let polling = false;
  async function pollUntilIdle() {
    if (polling) return;
    polling = true;
    for (let i = 0; i < 200; i++) {
      await new Promise((r) => setTimeout(r, 1200));
      await refresh();
      if (!S.scanning && !S.enriching && !S.update_checking) break;
    }
    polling = false;
  }

  scale();
  window.addEventListener('resize', scale);
  setInterval(() => { const c = $('#clock'); if (c) c.textContent = clock(); }, 20000);
  setInterval(pollBattery, 30000);
  window.addEventListener('focus', pollBattery);
  // La recherche de mise à jour part à l'ouverture, pendant l'animation. Trouvée à temps : on l'installe
  // (mises à jour automatiques) ou on demande après l'animation. Trop tard : une bannière le signale.
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const installsAlone = () => S.settings.auto_update && S.update.can_self_update;
  async function startupUpdate(splashDone) {
    let over = false;
    splashDone.then(() => { over = true; });
    await sleep(0);
    while (!over && S.update_checking && !(S.update.available && installsAlone())) {
      await Promise.race([splashDone, sleep(200)]);
      await refresh();
    }
    if (!over && S.update.available && installsAlone() && Splash.hold(`Mise à jour vers la version ${S.update.latest}…`)) {
      while (!over && S.update_checking) { await sleep(300); await refresh(); }
      if (!over && S.update.ready) {
        const r = await api('/api/update/apply', {});
        if (r && r.ok) return; // Orbit redémarre
      }
      Splash.skip();
    }
    const inTime = !S.update_checking;
    await splashDone;
    for (let i = 0; i < 600 && S.update_checking; i++) { await sleep(500); await refresh(); }
    const u = S.update;
    if (!u.available || S.update_checking) return;
    if (!installsAlone() && u.latest === S.settings.skip_version) return;
    // La question ne s'ouvre pas par-dessus ce que l'utilisateur a commencé à faire
    if (!installsAlone() && inTime && !S.modal && !hold) { openUpdateDialog(); return; }
    S.banner = true;
    render({ keep: true });
  }
  function openUpdateDialog() {
    S.banner = false;
    S.modal = { type: 'update', busy: false };
    render({ focus: 'u:yes' });
  }
  // « Plus tard », Retour : si l'utilisateur vient d'activer le curseur, la version se télécharge pour la prochaine fois
  function closeUpdateDialog() {
    S.modal = null;
    if (installsAlone() && !S.update.ready) api('/api/update/check', {}).then(() => pollUntilIdle());
    render({ keep: true });
  }
  async function installUpdate() {
    const u = S.update;
    if (!u.can_self_update) { api('/api/update/open', {}); S.modal = null; S.banner = false; render({ keep: true }); return; }
    const m = S.modal && S.modal.type === 'update' ? S.modal : (S.modal = { type: 'update' });
    if (m.busy) return;
    m.busy = true; S.banner = false;
    render({ focus: 'u:no' });
    if (!S.update.ready) {
      await api('/api/update/check', {});
      do { await sleep(400); await refresh(); } while (S.modal === m && S.update_checking);
    }
    if (S.modal !== m) return; // fermée pendant le téléchargement : on ne redémarre pas sans prévenir
    if (S.update.ready) {
      const r = await api('/api/update/apply', {});
      if (r && r.ok) return;
    }
    S.modal = null;
    render({ keep: true });
    toast(S.update.error || "Impossible d'installer la mise à jour maintenant", 6000);
  }
  const ICON_DL = '<svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 4v11M7 10.5l5 5 5-5M5 20h14"/></svg>';
  function bannerHTML() {
    if (!S.banner) return '';
    const u = S.update;
    const label = !u.can_self_update ? 'Télécharger' : u.ready ? 'Redémarrer' : 'Voir';
    const seen = S.banner === 'seen'; // l'entrée ne se rejoue pas à chaque rafraîchissement
    S.banner = 'seen';
    return `<div id="banner" class="${seen ? '' : 'in'}" role="status"><span class="ico">${ICON_DL}</span>
      <span class="txt"><b>${u.ready ? 'Mise à jour prête' : 'Mise à jour disponible'}</b><small>Orbit ${esc(u.latest)}</small></span>
      <button class="btn primary f" data-k="b:go" data-act="banner-go">${label}</button>
      <button class="bx f" data-k="b:x" data-act="banner-close" aria-label="Plus tard" title="Plus tard"><svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M3.5 3.5l9 9M12.5 3.5l-9 9"/></svg></button></div>`;
  }

  (async function init() {
    render();
    pollBattery();
    await refresh(true);
    const splashDone = Splash.start(!location.hash && !!S.settings && S.settings.splash !== false);
    await api('/api/scan', {});
    S.scanning = true;
    render({ keep: true });
    pollUntilIdle();
    startFromHash();
    startupUpdate(splashDone);
  })();

  // Ouvre directement un écran depuis l'adresse (#library, #detail, #settings, #add, #detect=chemin) :
  // pratique pour les captures d'écran et les tests. &pad=ps|xbox|switch|steam simule une manette.
  function startFromHash() {
    const parts = decodeURIComponent(location.hash.slice(1)).split('&');
    const want = parts[0].split('=');
    for (const q of parts.slice(1)) {
      const [k, v] = q.split('=');
      if (k === 'pad' && Input.PADS[v]) { Input.mode = 'pad'; Input.pad = v; }
    }
    const g = recent()[1] || recent()[0];
    if (want[0] === 'library') { S.sel = g && g.id; go('library'); }
    else if (want[0] === 'detail' && g) openDetail(g.id);
    else if (want[0] === 'settings') go('settings');
    else if (want[0] === 'add') go('add');
    else if (want[0] === 'detect') { go('add'); inspect(want.slice(1).join('=')); }
    else if (parts.length > 1) render({ keep: true });
  }
})();
