// Animation d'ouverture : un point fait le tour du logo au centre, puis le logo glisse à gauche et le nom apparaît.
// Le voile (#splash, dans index.html) couvre la page dès le départ ; on ne lance l'animation qu'une fois
// les réglages lus, pour qu'une animation désactivée ne se voie jamais. N'importe quel bouton la passe.
(function () {
  const HOLD_MS = 2400;
  const FADE_MS = 350;
  let el = document.getElementById('splash');
  let timer = null;
  // Résolue dès que le voile commence à partir (ou tout de suite s'il n'y en a pas)
  let left = null;
  const done = new Promise((r) => { left = r; });

  function remove() {
    if (el) el.remove();
    el = null;
    clearTimeout(timer);
    left();
  }
  function leave() {
    if (!el || el.classList.contains('out')) return;
    el.classList.add('out');
    clearTimeout(timer);
    left();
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
    // Garde le voile le temps d'installer une mise à jour, avec un mot d'explication
    hold(text) {
      if (!this.active()) return false;
      el.querySelector('.note').textContent = text;
      clearTimeout(timer);
      timer = setTimeout(leave, 25000);
      return true;
    },
    start(enabled) {
      if (!el) return done;
      if (!enabled || window.matchMedia('(prefers-reduced-motion: reduce)').matches) { remove(); return done; }
      slide();
      el.classList.add('play');
      clearTimeout(timer);
      timer = setTimeout(leave, HOLD_MS);
      return done;
    },
  };

  el.addEventListener('pointerdown', leave);
  // Filet de sécurité : si l'interface ne répond pas, le voile ne reste pas bloqué
  timer = setTimeout(remove, 6000);
})();
