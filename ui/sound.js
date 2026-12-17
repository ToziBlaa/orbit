// Petits sons de l'interface, fabriqués à la volée (aucun fichier audio) : doux, courts, discrets.
(function () {
  const Sound = { enabled: true };
  window.Sound = Sound;
  let ctx = null;
  let master = null;
  let holdNodes = null;
  let lastAt = {};

  function ensure() {
    if (!ctx) {
      const AC = window.AudioContext || window.webkitAudioContext;
      if (!AC) return null;
      ctx = new AC();
      master = ctx.createGain();
      master.gain.value = 0.55;
      master.connect(ctx.destination);
    }
    if (ctx.state === 'suspended') ctx.resume().catch(() => {});
    return ctx;
  }
  // Le navigateur n'autorise le son qu'après une action de l'utilisateur
  ['pointerdown', 'keydown', 'touchstart'].forEach((t) => window.addEventListener(t, ensure, { capture: true, passive: true }));

  // Une note : fréquence de départ -> d'arrivée, enveloppe courte
  function tone(f0, f1, dur, vol, type, when) {
    const c = ensure();
    if (!c) return;
    const t = c.currentTime + (when || 0);
    const o = c.createOscillator();
    const g = c.createGain();
    o.type = type || 'sine';
    o.frequency.setValueAtTime(f0, t);
    if (f1 !== f0) o.frequency.exponentialRampToValueAtTime(f1, t + dur);
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(vol, t + 0.012);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
    o.connect(g); g.connect(master);
    o.start(t); o.stop(t + dur + 0.03);
  }

  const SOUNDS = {
    move: () => tone(740, 620, 0.05, 0.05),
    hover: () => tone(900, 800, 0.035, 0.025),
    tab: () => { tone(480, 700, 0.1, 0.07); tone(960, 1400, 0.08, 0.025); },
    confirm: () => { tone(620, 930, 0.09, 0.08); tone(1240, 1860, 0.07, 0.03, 'triangle', 0.02); },
    back: () => tone(560, 340, 0.1, 0.07),
    on: () => { tone(600, 900, 0.07, 0.07); tone(900, 1200, 0.07, 0.06, 'sine', 0.06); },
    off: () => { tone(900, 600, 0.07, 0.07); tone(600, 420, 0.08, 0.06, 'sine', 0.06); },
    denied: () => tone(220, 180, 0.12, 0.07, 'triangle'),
    launch: () => { [523, 659, 784, 1046].forEach((f, i) => tone(f, f * 1.01, 0.28, 0.07, 'sine', i * 0.07)); tone(2093, 2093, 0.5, 0.02, 'sine', 0.2); },
  };

  Sound.play = function (name) {
    if (!Sound.enabled || !SOUNDS[name]) return;
    const now = performance.now();
    if (lastAt[name] && now - lastAt[name] < 35) return; // pas de rafale
    lastAt[name] = now;
    try { SOUNDS[name](); } catch (e) { /* le son n'est jamais indispensable */ }
  };

  // Pendant qu'on maintient pour lancer : une note qui monte pendant 1 seconde
  Sound.holdStart = function (ms) {
    if (!Sound.enabled) return;
    const c = ensure();
    if (!c || holdNodes) return;
    const t = c.currentTime;
    const o = c.createOscillator();
    const g = c.createGain();
    o.type = 'sine';
    o.frequency.setValueAtTime(220, t);
    o.frequency.exponentialRampToValueAtTime(880, t + ms / 1000);
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(0.06, t + 0.08);
    o.connect(g); g.connect(master);
    o.start(t);
    holdNodes = { o, g };
  };
  Sound.holdStop = function () {
    if (!holdNodes || !ctx) return;
    const { o, g } = holdNodes;
    holdNodes = null;
    const t = ctx.currentTime;
    g.gain.cancelScheduledValues(t);
    g.gain.setValueAtTime(Math.max(g.gain.value, 0.0001), t);
    g.gain.exponentialRampToValueAtTime(0.0001, t + 0.06);
    o.stop(t + 0.08);
  };
})();
