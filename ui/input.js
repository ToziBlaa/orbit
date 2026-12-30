// Entrées : clavier, souris et manette (Xbox, PlayStation, Switch), avec les bons symboles de boutons.
// Les symboles sont dessinés ici, en blanc, d'après la manette détectée.
(function () {
  const SHAPES = {
    cross: 'M7.5 7.5l9 9M16.5 7.5l-9 9',
    circle: 'M12 6.3a5.7 5.7 0 1 0 .01 0z',
    square: 'M7 7h10v10H7z',
    triangle: 'M12 6l6 10.5H6z',
  };

  // Pour chaque manette : étiquette de chaque action, et indices des boutons "standard" de la Gamepad API
  // (0 bas, 1 droite, 2 gauche, 3 haut). Sur Switch, "valider" est le bouton de droite (A).
  const PADS = {
    xbox: { name: 'Xbox', confirm: 'A', back: 'B', x: 'X', y: 'Y', lb: 'LB', rb: 'RB', lt: 'LT', rt: 'RT', menu: 'Menu', idx: { confirm: 0, back: 1 } },
    ps: { name: 'PlayStation', confirm: 'cross', back: 'circle', x: 'square', y: 'triangle', lb: 'L1', rb: 'R1', lt: 'L2', rt: 'R2', menu: 'Options', idx: { confirm: 0, back: 1 } },
    steam: { name: 'Steam Controller', confirm: 'A', back: 'B', x: 'X', y: 'Y', lb: 'L1', rb: 'R1', lt: 'L2', rt: 'R2', menu: 'Menu', idx: { confirm: 0, back: 1 } },
    switch: { name: 'Switch', confirm: 'A', back: 'B', x: 'Y', y: 'X', lb: 'L', rb: 'R', lt: 'ZL', rt: 'ZR', menu: '+', idx: { confirm: 1, back: 0 } },
  };
  const KEYS = { confirm: 'Entrée', back: 'Échap', x: 'X', y: 'Y', lb: 'Q', rb: 'E', lt: 'Pg↑', rt: 'Pg↓', menu: 'M' };

  const Input = {
    mode: 'kbd', // 'kbd' ou 'pad'
    pad: 'xbox',
    connected: false,
    onAction: () => {},
    onPadChange: () => {},
    PADS,
    padName() { return PADS[this.pad].name; },
  };

  /** Symbole d'une action selon la manette détectée (ou touche du clavier). */
  Input.glyph = function (action, size) {
    if (Input.mode !== 'pad') return `<span class="key">${KEYS[action] || action}</span>`;
    return Input.padGlyph(action, size);
  };
  /** Symbole d'une action sur la manette détectée, quel que soit l'appareil en cours d'utilisation */
  Input.padGlyph = function (action, size) {
    size = size || 28;
    const p = PADS[Input.pad];
    const label = p[action];
    if (['lb', 'rb', 'lt', 'rt', 'menu'].includes(action)) return `<span class="shoulder">${label}</span>`;
    const inner = SHAPES[label]
      ? `<path d="${SHAPES[label]}" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round"/>`
      : `<text x="12" y="16.6" text-anchor="middle" font-size="12.5" font-weight="700" fill="currentColor" font-family="Segoe UI,Arial,sans-serif">${label}</text>`;
    return `<svg class="g" width="${size}" height="${size}" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="10.5" fill="none" stroke="currentColor" stroke-width="1.5"/>${inner}</svg>`;
  };

  // Icônes des appareils (pied de page), toutes blanches.
  // Clavier, souris, Xbox, PlayStation et Steam : Font Awesome Free 6.7 (CC BY 4.0, fontawesome.com).
  // Switch : dessin maison (aucun jeu d'icônes libre n'a le logo Nintendo).
  const FA = {
    kbd: [576, 512, 'M64 64C28.7 64 0 92.7 0 128L0 384c0 35.3 28.7 64 64 64l448 0c35.3 0 64-28.7 64-64l0-256c0-35.3-28.7-64-64-64L64 64zm16 64l32 0c8.8 0 16 7.2 16 16l0 32c0 8.8-7.2 16-16 16l-32 0c-8.8 0-16-7.2-16-16l0-32c0-8.8 7.2-16 16-16zM64 240c0-8.8 7.2-16 16-16l32 0c8.8 0 16 7.2 16 16l0 32c0 8.8-7.2 16-16 16l-32 0c-8.8 0-16-7.2-16-16l0-32zm16 80l32 0c8.8 0 16 7.2 16 16l0 32c0 8.8-7.2 16-16 16l-32 0c-8.8 0-16-7.2-16-16l0-32c0-8.8 7.2-16 16-16zm80-176c0-8.8 7.2-16 16-16l32 0c8.8 0 16 7.2 16 16l0 32c0 8.8-7.2 16-16 16l-32 0c-8.8 0-16-7.2-16-16l0-32zm16 80l32 0c8.8 0 16 7.2 16 16l0 32c0 8.8-7.2 16-16 16l-32 0c-8.8 0-16-7.2-16-16l0-32c0-8.8 7.2-16 16-16zM160 336c0-8.8 7.2-16 16-16l224 0c8.8 0 16 7.2 16 16l0 32c0 8.8-7.2 16-16 16l-224 0c-8.8 0-16-7.2-16-16l0-32zM272 128l32 0c8.8 0 16 7.2 16 16l0 32c0 8.8-7.2 16-16 16l-32 0c-8.8 0-16-7.2-16-16l0-32c0-8.8 7.2-16 16-16zM256 240c0-8.8 7.2-16 16-16l32 0c8.8 0 16 7.2 16 16l0 32c0 8.8-7.2 16-16 16l-32 0c-8.8 0-16-7.2-16-16l0-32zM368 128l32 0c8.8 0 16 7.2 16 16l0 32c0 8.8-7.2 16-16 16l-32 0c-8.8 0-16-7.2-16-16l0-32c0-8.8 7.2-16 16-16zM352 240c0-8.8 7.2-16 16-16l32 0c8.8 0 16 7.2 16 16l0 32c0 8.8-7.2 16-16 16l-32 0c-8.8 0-16-7.2-16-16l0-32zM464 128l32 0c8.8 0 16 7.2 16 16l0 32c0 8.8-7.2 16-16 16l-32 0c-8.8 0-16-7.2-16-16l0-32c0-8.8 7.2-16 16-16zM448 240c0-8.8 7.2-16 16-16l32 0c8.8 0 16 7.2 16 16l0 32c0 8.8-7.2 16-16 16l-32 0c-8.8 0-16-7.2-16-16l0-32zm16 80l32 0c8.8 0 16 7.2 16 16l0 32c0 8.8-7.2 16-16 16l-32 0c-8.8 0-16-7.2-16-16l0-32c0-8.8 7.2-16 16-16z'],
    mouse: [384, 512, 'M0 192l176 0L176 0 160 0C71.6 0 0 71.6 0 160l0 32zm0 32L0 352c0 88.4 71.6 160 160 160l64 0c88.4 0 160-71.6 160-160l0-128-192 0L0 224zm384-32l0-32C384 71.6 312.4 0 224 0L208 0l0 192 176 0z'],
    xbox: [512, 512, 'M369.9 318.2c44.3 54.3 64.7 98.8 54.4 118.7-7.9 15.1-56.7 44.6-92.6 55.9-29.6 9.3-68.4 13.3-100.4 10.2-38.2-3.7-76.9-17.4-110.1-39C93.3 445.8 87 438.3 87 423.4c0-29.9 32.9-82.3 89.2-142.1 32-33.9 76.5-73.7 81.4-72.6 9.4 2.1 84.3 75.1 112.3 109.5zM188.6 143.8c-29.7-26.9-58.1-53.9-86.4-63.4-15.2-5.1-16.3-4.8-28.7 8.1-29.2 30.4-53.5 79.7-60.3 122.4-5.4 34.2-6.1 43.8-4.2 60.5 5.6 50.5 17.3 85.4 40.5 120.9 9.5 14.6 12.1 17.3 9.3 9.9-4.2-11-.3-37.5 9.5-64 14.3-39 53.9-112.9 120.3-194.4zm311.6 63.5C483.3 127.3 432.7 77 425.6 77c-7.3 0-24.2 6.5-36 13.9-23.3 14.5-41 31.4-64.3 52.8C367.7 197 427.5 283.1 448.2 346c6.8 20.7 9.7 41.1 7.4 52.3-1.7 8.5-1.7 8.5 1.4 4.6 6.1-7.7 19.9-31.3 25.4-43.5 7.4-16.2 15-40.2 18.6-58.7 4.3-22.5 3.9-70.8-.8-93.4zM141.3 43C189 40.5 251 77.5 255.6 78.4c.7.1 10.4-4.2 21.6-9.7 63.9-31.1 94-25.8 107.4-25.2-63.9-39.3-152.7-50-233.9-11.7-23.4 11.1-24 11.9-9.4 11.2z'],
    ps: [576, 512, 'M570.9 372.3c-11.3 14.2-38.8 24.3-38.8 24.3L327 470.2v-54.3l150.9-53.8c17.1-6.1 19.8-14.8 5.8-19.4-13.9-4.6-39.1-3.3-56.2 2.9L327 381.1v-56.4c23.2-7.8 47.1-13.6 75.7-16.8 40.9-4.5 90.9.6 130.2 15.5 44.2 14 49.2 34.7 38 48.9zm-224.4-92.5v-139c0-16.3-3-31.3-18.3-35.6-11.7-3.8-19 7.1-19 23.4v347.9l-93.8-29.8V32c39.9 7.4 98 24.9 129.2 35.4C424.1 94.7 451 128.7 451 205.2c0 74.5-46 102.8-104.5 74.6zM43.2 410.2c-45.4-12.8-53-39.5-32.3-54.8 19.1-14.2 51.7-24.9 51.7-24.9l134.5-47.8v54.5l-96.8 34.6c-17.1 6.1-19.7 14.8-5.8 19.4 13.9 4.6 39.1 3.3 56.2-2.9l46.4-16.9v48.8c-51.6 9.3-101.4 7.3-153.9-10z'],
    steam: [496, 512, 'M496 256c0 137-111.2 248-248.4 248-113.8 0-209.6-76.3-239-180.4l95.2 39.3c6.4 32.1 34.9 56.4 68.9 56.4 39.2 0 71.9-32.4 70.2-73.5l84.5-60.2c52.1 1.3 95.8-40.9 95.8-93.5 0-51.6-42-93.5-93.7-93.5s-93.7 42-93.7 93.5v1.2L176.6 279c-15.5-.9-30.7 3.4-43.5 12.1L0 236.1C10.2 108.4 117.1 8 247.6 8 384.8 8 496 119 496 256zM155.7 384.3l-30.5-12.6a52.79 52.79 0 0 0 27.2 25.8c26.9 11.2 57.8-1.6 69-28.4 5.4-13 5.5-27.3.1-40.3-5.4-13-15.5-23.2-28.5-28.6-12.9-5.4-26.7-5.2-38.9-.6l31.5 13c19.8 8.2 29.2 30.9 20.9 50.7-8.3 19.9-31 29.2-50.8 21zm173.8-129.9c-34.4 0-62.4-28-62.4-62.3s28-62.3 62.4-62.3 62.4 28 62.4 62.3-27.9 62.3-62.4 62.3zm.1-15.6c25.9 0 46.9-21 46.9-46.8 0-25.9-21-46.8-46.9-46.8s-46.9 21-46.9 46.8c.1 25.8 21.1 46.8 46.9 46.8z'],
  };
  const D = '#0f1012'; // couleur du fond, pour les creux du dessin Switch
  const circ = (x, y, r) => `<circle cx="${x}" cy="${y}" r="${r}" fill="${D}"/>`;
  const SWITCH = `<rect x="3" y="3" width="17" height="34" rx="8.5" fill="#fff"/><rect x="44" y="3" width="17" height="34" rx="8.5" fill="#fff"/><rect x="23" y="6" width="18" height="28" rx="2.5" fill="#fff"/><rect x="25.5" y="8.5" width="13" height="23" rx="1" fill="${D}"/>${circ(11.5, 13, 3.8)}${circ(52.5, 27, 3.8)}${circ(52.5, 12, 1.6)}${circ(48.5, 16, 1.6)}${circ(56.5, 16, 1.6)}${circ(11.5, 27, 1.8)}`;
  const NAMES = { kbd: 'Clavier et souris', xbox: 'Manette Xbox', ps: 'Manette PlayStation', switch: 'Manette Switch', steam: 'Steam Controller' };
  const H = 26;
  const one = (w, h, body, label, dim) => `<svg class="dev${dim ? ' dim' : ''}" height="${H}" width="${Math.round((H * w) / h)}" viewBox="0 0 ${w} ${h}" role="img" aria-label="${label}">${body}</svg>`;
  const fromFA = (k, label, dim) => one(FA[k][0], FA[k][1], `<path fill="#fff" d="${FA[k][2]}"/>`, label, dim);
  Input.deviceIcon = function (type, dim) {
    if (type === 'kbd') return fromFA('kbd', NAMES.kbd, dim) + fromFA('mouse', '', dim);
    if (type === 'switch') return one(64, 40, SWITCH, NAMES.switch, dim);
    return fromFA(type, NAMES[type], dim);
  };
  /** Appareil en cours d'utilisation, et manette branchée en retrait quand on joue au clavier */
  Input.deviceHTML = function () {
    if (Input.mode === 'pad') return Input.deviceIcon(Input.pad);
    return Input.deviceIcon('kbd') + (Input.connected ? Input.deviceIcon(Input.pad, true) : '');
  };

  function detectType(id) {
    const s = (id || '').toLowerCase();
    if (/054c|dualshock|dualsense|playstation|sony/.test(s)) return 'ps';
    if (/28de|steam/.test(s)) return 'steam';
    if (/057e|nintendo|switch|joy-con|pro controller/.test(s)) return 'switch';
    return 'xbox';
  }

  // ---------------------------------------------------------------- navigation spatiale

  function focusables() {
    const root = document.querySelector('#modal.show') || document.getElementById('app');
    return [...root.querySelectorAll('.f')].filter((el) => {
      const r = el.getBoundingClientRect();
      return r.width > 0 && r.height > 0 && !el.disabled;
    });
  }

  Input.focusFirst = function (selector) {
    const root = document.querySelector('#modal.show') || document.getElementById('screen') || document.getElementById('app');
    let el = (selector && root.querySelector(selector)) || root.querySelector('[data-autofocus]') || root.querySelector('.f');
    if (!el) el = focusables()[0];
    if (el) focusEl(el);
  };

  function focusEl(el) {
    el.focus({ preventScroll: true });
    el.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    // Sur l'accueil, la première rangée ramène tout en haut (on revoit le héros, comme au démarrage)
    const home = el.closest('.home');
    if (home && el.closest('.row') === home.querySelector('.row')) home.scrollTo({ top: 0 });
  }
  Input.focusEl = focusEl;

  function move(dir) {
    const els = focusables();
    let cur = document.activeElement;
    if (!els.includes(cur)) {
      Input.focusFirst();
      return;
    }
    const r = cur.getBoundingClientRect();
    const c = { x: r.left + r.width / 2, y: r.top + r.height / 2 };
    let best = null;
    let bestScore = Infinity;
    for (const el of els) {
      if (el === cur) continue;
      const q = el.getBoundingClientRect();
      const d = { x: q.left + q.width / 2 - c.x, y: q.top + q.height / 2 - c.y };
      let along, across;
      if (dir === 'right') { if (d.x <= 4) continue; along = d.x; across = Math.abs(d.y); }
      else if (dir === 'left') { if (d.x >= -4) continue; along = -d.x; across = Math.abs(d.y); }
      else if (dir === 'down') { if (d.y <= 4) continue; along = d.y; across = Math.abs(d.x); }
      else { if (d.y >= -4) continue; along = -d.y; across = Math.abs(d.x); }
      const score = along + across * 3;
      if (score < bestScore) { bestScore = score; best = el; }
    }
    if (best) { focusEl(best); Sound.play('move'); }
  }
  Input.move = move;

  function fire(action) {
    // Pendant l'animation d'ouverture, le premier bouton la passe sans rien déclencher dessous
    if (window.Splash && Splash.active()) { Splash.skip(); return; }
    if (['up', 'down', 'left', 'right'].includes(action)) {
      if (Input.onAction(action)) return;
      move(action);
      return;
    }
    if (action === 'confirm') {
      if (Input.onAction('confirm')) return;
      const el = document.activeElement;
      if (el && el.classList && el.classList.contains('f') && el.tagName !== 'INPUT') el.click();
      return;
    }
    Input.onAction(action);
  }
  Input.fire = fire;
  Input.onRelease = function () {};

  // ---------------------------------------------------------------- clavier

  const KEYMAP = {
    ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right',
    Enter: 'confirm', Escape: 'back', Backspace: 'back',
    x: 'x', X: 'x', y: 'y', Y: 'y', q: 'lb', Q: 'lb', e: 'rb', E: 'rb', PageUp: 'lt', PageDown: 'rt', m: 'menu', M: 'menu',
  };

  document.addEventListener('keydown', (e) => {
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    if (e.key === 'F11') {
      e.preventDefault();
      Input.onAction('fullscreen');
      return;
    }
    const a = KEYMAP[e.key];
    if (!a) return;
    if (a === 'confirm' && e.repeat) { e.preventDefault(); return; } // maintenir Entrée ne répète pas l'action
    const typing = e.target && e.target.tagName === 'INPUT';
    if (typing && !['up', 'down', 'back', 'confirm'].includes(a)) return; // on laisse écrire
    if (typing && a === 'back' && e.key === 'Backspace') return;
    if (Input.mode !== 'kbd') {
      Input.mode = 'kbd';
      Input.onPadChange();
    }
    e.preventDefault();
    if (typing && a === 'confirm') { Input.onAction('input-enter'); return; }
    fire(a);
  });
  document.addEventListener('keyup', (e) => { if (KEYMAP[e.key] === 'confirm') Input.onRelease('confirm'); });
  document.addEventListener('mousemove', () => {
    if (Input.mode !== 'kbd' && Input._lastPadAt && Date.now() - Input._lastPadAt > 1500) {
      Input.mode = 'kbd';
      Input.onPadChange();
    }
  });

  // ---------------------------------------------------------------- manette

  const held = {}; // direction -> { since, last }
  const prevBtn = [];
  function pressRepeat(dir, down, now) {
    if (!down) { delete held[dir]; return; }
    const h = held[dir];
    if (!h) { held[dir] = { since: now, last: now }; fire(dir); return; }
    if (now - h.since > 380 && now - h.last > 105) { h.last = now; fire(dir); }
  }

  function poll() {
    const list = navigator.getGamepads ? navigator.getGamepads() : [];
    const gp = [...list].find((p) => p && p.connected);
    const was = Input.connected;
    Input.connected = !!gp;
    let changed = was !== Input.connected;
    if (gp && Input.mode !== 'pad' && Input.pad !== detectType(gp.id)) { Input.pad = detectType(gp.id); changed = true; }
    if (changed) Input.onPadChange();
    if (gp) {
      const now = performance.now();
      const b = (i) => !!(gp.buttons[i] && gp.buttons[i].pressed);
      const ax = gp.axes[0] || 0;
      const ay = gp.axes[1] || 0;
      const dirs = {
        up: b(12) || ay < -0.55,
        down: b(13) || ay > 0.55,
        left: b(14) || ax < -0.55,
        right: b(15) || ax > 0.55,
      };
      const anything = Object.values(dirs).some(Boolean) || gp.buttons.some((x) => x.pressed);
      if (anything) {
        Input._lastPadAt = Date.now();
        const type = detectType(gp.id);
        if (Input.mode !== 'pad' || Input.pad !== type) {
          Input.mode = 'pad';
          Input.pad = type;
          Input.onPadChange();
        }
      }
      for (const d of Object.keys(dirs)) pressRepeat(d, dirs[d], now);
      const map = PADS[Input.pad].idx;
      const btn = { [map.confirm]: 'confirm', [map.back]: 'back', 2: 'x', 3: 'y', 4: 'lb', 5: 'rb', 6: 'lt', 7: 'rt', 9: 'menu' };
      for (const i of Object.keys(btn)) {
        const down = b(+i);
        if (down && !prevBtn[i]) fire(btn[i]);
        if (!down && prevBtn[i] && btn[i] === 'confirm') Input.onRelease('confirm');
        prevBtn[i] = down;
      }
    }
    requestAnimationFrame(poll);
  }
  requestAnimationFrame(poll);
  window.addEventListener('gamepadconnected', () => Input.onPadChange());
  window.addEventListener('gamepaddisconnected', () => Input.onPadChange());

  window.Input = Input;
})();
