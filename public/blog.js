const motion = document.querySelector('.motion'), film = document.querySelector('.cover video');
motion.hidden = false;
const speed = matchMedia('(prefers-reduced-motion: reduce)');
const pace = () => { film.playbackRate = speed.matches ? 0.5 : 1; };
speed.addEventListener?.('change', pace);
pace();
motion.addEventListener('click', async () => {
  if (!film.paused) return film.pause();
  try { await film.play(); }
  catch { motion.textContent = 'Retry visual'; }
});
for (const change of ['play', 'pause']) film.addEventListener(change, () => {
  film.toggleAttribute('data-playing', !film.paused);
  motion.textContent = film.paused ? 'Play visual' : 'Pause visual';
  motion.setAttribute('aria-pressed', String(!film.paused));
});
new IntersectionObserver(rows => { if (!rows[0].isIntersecting) film.pause(); }).observe(film);
document.addEventListener('visibilitychange', () => { if (document.hidden) film.pause(); });

for (const chooser of document.querySelectorAll('.chooser')) {
  const links = [...chooser.querySelectorAll('.options a')];
  const show = selected => {
    for (const link of links) {
      const panel = document.getElementById(link.hash.slice(1));
      panel.hidden = link !== selected;
      if (panel.hidden) link.removeAttribute('aria-current');
      else link.setAttribute('aria-current', 'true');
    }
  };
  for (const link of links) link.addEventListener('click', event => {
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    show(link);
    history.replaceState(null, '', link.hash);
  });
  const sync = () => show(links.find(link => link.hash === location.hash) ?? links[0]);
  sync();
  addEventListener('hashchange', sync);
}

for (const meter of document.querySelectorAll('[data-bands]')) {
  const slider = meter.querySelector('input'), output = meter.querySelector('output');
  const lines = Array.from({length:64}, () => document.createElement('i'));
  meter.querySelector('.ruler').append(...lines);
  const edge = n => Math.round(40 * (14000 / 40) ** (n / 64)).toLocaleString('en-US');
  const draw = () => {
    const n = slider.valueAsNumber;
    output.value = n + ' · ' + edge(n - 1) + ' to ' + edge(n) + ' Hz';
    slider.setAttribute('aria-valuetext', output.value);
    lines.forEach((line,i) => line.classList.toggle('selected', i === n - 1));
  };
  slider.addEventListener('input', draw);
  draw();
  meter.hidden = false;
}
