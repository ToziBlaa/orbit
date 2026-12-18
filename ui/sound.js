// Sons de l'interface. S'il y a des enregistrements dans ui/sounds/ (navigation, default_activation, into_game_detail,
// launch_game), on les joue ; sinon, ou en attendant leur chargement, on retombe sur des sons fabriqués à la volée.
// Principes : des notes FIXES (jamais de glissando, c'est ce qui sonne « dessin animé »), des timbres de cloche
// doux, des attaques rondes, un peu d'écho de salle et un filtre qui coupe les aigus durs. Tout reste très discret.
(function () {
  const Sound = { enabled: true };
  window.Sound = Sound;
  let ctx = null;
  let bus = null;
  let holdH = null;
  const lastAt = {};

  // ---------------------------------------------------------------- chaîne audio (identique en direct et en test hors ligne)
  function impulse(c) {
    const len = Math.floor(c.sampleRate * 0.9);
    const buf = c.createBuffer(2, len, c.sampleRate);
    for (let ch = 0; ch < 2; ch++) {
      const d = buf.getChannelData(ch);
      for (let i = 0; i < len; i++) d[i] = (Math.random() * 2 - 1) * Math.pow(1 - i / len, 2.6);
    }
    return buf;
  }
  function chain(c) {
    const input = c.createGain();
    const lp = c.createBiquadFilter(); lp.type = 'lowpass'; lp.frequency.value = 6500; lp.Q.value = 0.4;
    const master = c.createGain(); master.gain.value = 0.9;
    const conv = c.createConvolver(); conv.buffer = impulse(c);
    const wet = c.createGain(); wet.gain.value = 0.28;
    const comp = c.createDynamicsCompressor(); comp.threshold.value = -20; comp.ratio.value = 3; comp.attack.value = 0.003; comp.release.value = 0.2;
    input.connect(lp); lp.connect(master);
    lp.connect(conv); conv.connect(wet); wet.connect(master);
    master.connect(comp); comp.connect(c.destination);
    return input;
  }

  function ensure() {
    if (!ctx) {
      const AC = window.AudioContext || window.webkitAudioContext;
      if (!AC) return null;
      ctx = new AC();
      bus = chain(ctx);
      loadSamples(ctx);
    }
    if (ctx.state === 'suspended') ctx.resume().catch(() => {});
    return ctx;
  }
  // Le navigateur n'autorise le son qu'après une action de l'utilisateur
  ['pointerdown', 'keydown', 'touchstart'].forEach((t) => window.addEventListener(t, ensure, { capture: true, passive: true }));

  // ---------------------------------------------------------------- briques
  // Une note de cloche douce : hauteur fixe, attaque ronde, décroissance naturelle
  function note(c, out, t, f, o) {
    o = o || {};
    const dur = o.dur || 0.25, vol = o.vol || 0.05, att = o.att || 0.006;
    const partials = o.partials || [[1, 1], [2, 0.16], [3.01, 0.05]];
    const g = c.createGain();
    g.gain.setValueAtTime(0, t);
    g.gain.linearRampToValueAtTime(vol, t + att);
    g.gain.setTargetAtTime(0, t + att, dur / 4.5);
    partials.forEach(([m, a]) => {
      const os = c.createOscillator(); os.type = o.type || 'sine'; os.frequency.value = f * m;
      const pg = c.createGain(); pg.gain.value = a;
      os.connect(pg); pg.connect(g);
      os.start(t); os.stop(t + att + dur * 1.7);
    });
    g.connect(out);
  }
  // Un très léger « tic » de bois : bruit filtré, quelques millisecondes
  function tick(c, out, t, f, vol, dur) {
    const n = Math.floor(c.sampleRate * 0.06);
    const buf = c.createBuffer(1, n, c.sampleRate);
    const d = buf.getChannelData(0);
    for (let i = 0; i < n; i++) d[i] = Math.random() * 2 - 1;
    const src = c.createBufferSource(); src.buffer = buf;
    const bp = c.createBiquadFilter(); bp.type = 'bandpass'; bp.frequency.value = f; bp.Q.value = 1.1;
    const g = c.createGain(); g.gain.setValueAtTime(vol, t); g.gain.setTargetAtTime(0, t, dur / 4);
    src.connect(bp); bp.connect(g); g.connect(out);
    src.start(t); src.stop(t + 0.06);
  }

  // ---------------------------------------------------------------- enregistrements (facultatifs)
  const FILES = ['navigation', 'default_activation', 'into_game_detail', 'launch_game'];
  const buffers = {};
  let loading = false;
  let sbus = null;
  function loadSamples(c) {
    if (loading) return;
    loading = true;
    FILES.forEach((f) => {
      fetch('/sounds/' + f + '.wav')
        .then((r) => (r.ok ? r.arrayBuffer() : null))
        .then((b) => (b ? c.decodeAudioData(b) : null))
        .then((buf) => { if (buf) buffers[f] = buf; })
        .catch(() => {});
    });
  }
  const samplesReady = () => FILES.every((f) => buffers[f]);
  // rôle -> [fichier, vitesse de lecture, volume, délai en secondes]. Les fichiers sont déjà au même niveau.
  const SAMPLED = {
    move: [['navigation', 1, 0.6, 0]],
    hover: [['navigation', 1.25, 0.3, 0]],
    tab: [['navigation', 0.75, 0.8, 0]],
    confirm: [['default_activation', 1, 0.7, 0]],
    open: [['into_game_detail', 1, 0.9, 0]],
    back: [['into_game_detail', 0.8, 0.8, 0]],
    on: [['default_activation', 1.12, 0.7, 0]],
    off: [['default_activation', 0.89, 0.7, 0]],
    denied: [['default_activation', 0.6, 0.8, 0], ['default_activation', 0.6, 0.8, 0.11]],
    launch: [['launch_game', 1, 0.8, 0]],
  };
  function playSampled(c, out, name, t) {
    SAMPLED[name].forEach(([f, rate, vol, delay]) => {
      const s = c.createBufferSource(); s.buffer = buffers[f]; s.playbackRate.value = rate;
      const g = c.createGain(); g.gain.value = vol;
      s.connect(g); g.connect(out); s.start(t + delay);
    });
  }

  // ---------------------------------------------------------------- les sons de secours (fabriqués)
  const SOUNDS = {
    // déplacement : un tic rond, presque imperceptible
    move: (c, o, t) => { tick(c, o, t, 2400, 0.05, 0.03); note(c, o, t, 1175, { dur: 0.07, vol: 0.022, partials: [[1, 1], [2, 0.08]] }); },
    hover: (c, o, t) => note(c, o, t, 1568, { dur: 0.045, vol: 0.011, partials: [[1, 1]] }),
    // changement d'onglet : deux petites notes qui montent d'une tierce
    tab: (c, o, t) => { note(c, o, t, 587, { dur: 0.13, vol: 0.04 }); note(c, o, t + 0.06, 740, { dur: 0.18, vol: 0.038 }); },
    // valider : deux notes de cloche (quinte), la seconde plus longue
    confirm: (c, o, t) => { note(c, o, t, 659, { dur: 0.16, vol: 0.05 }); note(c, o, t + 0.075, 988, { dur: 0.34, vol: 0.05 }); },
    open: (c, o, t) => { note(c, o, t, 659, { dur: 0.16, vol: 0.05 }); note(c, o, t + 0.075, 988, { dur: 0.34, vol: 0.05 }); },
    // retour : deux notes qui descendent doucement
    back: (c, o, t) => { note(c, o, t, 659, { dur: 0.12, vol: 0.04 }); note(c, o, t + 0.06, 494, { dur: 0.22, vol: 0.036 }); },
    on: (c, o, t) => { note(c, o, t, 659, { dur: 0.12, vol: 0.04 }); note(c, o, t + 0.07, 880, { dur: 0.26, vol: 0.04 }); },
    off: (c, o, t) => { note(c, o, t, 880, { dur: 0.12, vol: 0.04 }); note(c, o, t + 0.07, 659, { dur: 0.26, vol: 0.036 }); },
    // refus : deux petits coups graves, mats
    denied: (c, o, t) => { note(c, o, t, 175, { dur: 0.1, vol: 0.06, partials: [[1, 1], [2, 0.3]] }); note(c, o, t + 0.11, 165, { dur: 0.14, vol: 0.055, partials: [[1, 1], [2, 0.3]] }); },
    // lancement : une nappe chaude (do majeur ajouté), attaque lente, longue résonance
    launch: (c, o, t) => {
      [[261.6, 0.03], [329.6, 0.03], [392, 0.028], [523.3, 0.026], [659.3, 0.02]].forEach(([f, v], i) =>
        note(c, o, t + i * 0.02, f, { dur: 1.5, vol: v, att: 0.2, partials: [[1, 1], [2, 0.12]] }));
      note(c, o, t + 0.28, 1046.5, { dur: 0.9, vol: 0.014, att: 0.01, partials: [[1, 1]] });
    },
  };

  Sound.play = function (name) {
    if (!Sound.enabled || !SOUNDS[name]) return;
    const now = performance.now();
    if (lastAt[name] && now - lastAt[name] < 35) return; // pas de rafale
    lastAt[name] = now;
    try {
      const c = ensure();
      if (!c) return;
      if (samplesReady() && SAMPLED[name]) {
        if (!sbus) { sbus = c.createGain(); sbus.connect(c.destination); }
        playSampled(c, sbus, name, c.currentTime + 0.005);
      }
      else SOUNDS[name](c, bus, c.currentTime + 0.005);
    } catch (e) { /* le son n'est jamais indispensable */ }
  };

  // ---------------------------------------------------------------- maintien : une nappe qui s'ouvre (le volume et la brillance montent, pas la hauteur)
  function hold(c, out, t, ms) {
    const dur = ms / 1000, peak = 0.04;
    const f = c.createBiquadFilter(); f.type = 'lowpass'; f.Q.value = 0.6;
    f.frequency.setValueAtTime(320, t); f.frequency.exponentialRampToValueAtTime(2400, t + dur);
    const g = c.createGain(); g.gain.setValueAtTime(0, t); g.gain.linearRampToValueAtTime(peak, t + dur);
    const oscs = [196, 294, 392].map((fr) => { const o = c.createOscillator(); o.type = 'triangle'; o.frequency.value = fr; o.connect(f); o.start(t); return o; });
    f.connect(g); g.connect(out);
    return {
      stop(at) {
        const cur = peak * Math.max(0, Math.min(1, (at - t) / dur));
        g.gain.cancelScheduledValues(at); g.gain.setValueAtTime(cur, at); g.gain.setTargetAtTime(0, at, 0.02);
        oscs.forEach((o) => o.stop(at + 0.16));
      },
    };
  }
  Sound.holdStart = function (ms) {
    if (!Sound.enabled) return;
    const c = ensure();
    if (!c || holdH || samplesReady()) return; // avec les enregistrements : pas de son pendant le maintien, la roue suffit
    holdH = hold(c, bus, c.currentTime + 0.005, ms);
  };
  Sound.holdStop = function () {
    if (!holdH || !ctx) return;
    const h = holdH; holdH = null;
    h.stop(ctx.currentTime);
  };

  // Pour fabriquer un aperçu hors ligne (tests) : mêmes sons, même chaîne
  Sound._lab = { chain, SOUNDS, hold, SAMPLED, buffers, playSampled, samplesReady };
})();
