// Animation d'ouverture : un point fait le tour du logo au centre, puis le logo glisse à gauche et le nom apparaît.
// Le voile (#splash, dans index.html) couvre la page dès le départ ; on ne lance l'animation qu'une fois
// les réglages lus, pour qu'une animation désactivée ne se voie jamais. N'importe quel bouton la passe.
(function () {
  const HOLD_MS = 2400;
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

  // Le nom occupe déjà sa place : on décale le logo pour qu'il soit au centre, puis il glisse jusqu'à la sienne.
  // (Animation lancée ici car la distance dépend de la largeur du nom ; « transform » reste joué par la carte graphique.)
  function slide() {
    const mark = el.querySelector('.mark');
    const shift = el.clientWidth / 2 - (mark.offsetLeft + mark.offsetWidth / 2);
    mark.animate([{ transform: `translateX(${shift}px)` }, { transform: 'translateX(0px)' }], { id: 'splash-slide', duration: 550, delay: 1250, easing: 'cubic-bezier(.6, 0, .2, 1)', fill: 'both' });
  }

  window.Splash = {
    active: () => !!el && !el.classList.contains('out'),
    skip: leave,
    start(enabled) {
      if (!el) return;
      if (!enabled || window.matchMedia('(prefers-reduced-motion: reduce)').matches) { remove(); return; }
      slide();
      el.classList.add('play');
      clearTimeout(timer);
      timer = setTimeout(leave, HOLD_MS);
    },
  };

  el.addEventListener('pointerdown', leave);
  // Filet de sécurité : si l'interface ne répond pas, le voile ne reste pas bloqué
  timer = setTimeout(remove, 6000);
})();
