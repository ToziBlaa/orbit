// Animation d'ouverture : un point fait le tour du logo, puis le logo et le nom apparaissent.
// Le voile (#splash, dans index.html) couvre la page dès le départ ; on ne lance l'animation qu'une fois
// les réglages lus, pour qu'une animation désactivée ne se voie jamais. N'importe quel bouton la passe.
(function () {
  const HOLD_MS = 2000;
  const FADE_MS = 350;
  let el = document.getElementById('splash');
  let timer = null;

  function remove() {
    if (el) el.remove();
    el = null;
    clearTimeout(timer);
  }
  function leave() {
    if (!el || el.classList.contains('out')) return;
    el.classList.add('out');
    clearTimeout(timer);
    timer = setTimeout(remove, FADE_MS);
  }

  window.Splash = {
    active: () => !!el && !el.classList.contains('out'),
    skip: leave,
    start(enabled) {
      if (!el) return;
      if (!enabled || window.matchMedia('(prefers-reduced-motion: reduce)').matches) { remove(); return; }
      el.classList.add('play');
      clearTimeout(timer);
      timer = setTimeout(leave, HOLD_MS);
    },
  };

  el.addEventListener('pointerdown', leave);
  // Filet de sécurité : si l'interface ne répond pas, le voile ne reste pas bloqué
  timer = setTimeout(remove, 6000);
})();
