// The guides and the blog are plain pages, and every word is in them without this. It lets the planet move once the words
// are there, and sends the page to a computer. It counts nothing; that is count.js.

const film = document.querySelector('.planet video'), calm = matchMedia('(prefers-reduced-motion: reduce)');
if (film && !navigator.connection?.saveData) {
  // It rests while the words cover it and while the tab is away. Whoever asked their browser to save data gets the still
  // picture, and whoever asked for less motion a planet that takes its time.
  const near = new Set();
  const go = () => {
    film.playbackRate = calm.matches ? 0.5 : 1;
    if (near.size && !document.hidden && !document.documentElement.dataset.live) film.play().catch(() => {});
    else film.pause();
  };
  film.addEventListener('playing', () => film.setAttribute('data-on', ''));
  const seen = new IntersectionObserver(all => {
    for (const { isIntersecting, target } of all) isIntersecting ? near.add(target) : near.delete(target);
    if (document.readyState === 'complete') go();
  });
  document.querySelectorAll('.sky').forEach(sky => seen.observe(sky));
  // The words and the still picture come first; the film is fetched after them.
  // A page that draws the planet itself only wants the film when that fails.
  const begin = () => (document.readyState === 'complete' ? go() : addEventListener('load', go));
  document.documentElement.dataset.live ? addEventListener('film', begin) : begin();
  document.addEventListener('visibilitychange', go);
  calm.addEventListener('change', go);
}

// A phone can't run the app, but it can hand this page to the computer that can. Where a page can neither share nor copy,
// the link is left to do what it says: it opens a letter to oneself.
for (const button of document.querySelectorAll('[data-do=send]')) {
  button.addEventListener('click', event => {
    if (!navigator.share && !navigator.clipboard) return;
    event.preventDefault();
    const said = button.querySelector('[data-send]') ?? button;
    const copy = async () => {
      try {
        await navigator.clipboard.writeText(location.href);
        said.textContent = 'Copied. Paste it to yourself.';
      } catch {
        said.textContent = 'Open wavelineapp.com on your computer.';
      }
    };
    if (!navigator.share) return copy();
    // Whoever looked at it and chose nothing wants nothing.
    navigator.share({ title: document.title, text: 'The music visualizer for my computer', url: location.href }).catch(why => why?.name === 'AbortError' || copy());
  });
}

// One answer at a time. Without this all of them stand there, one under the other.
for (const chooser of document.querySelectorAll('.chooser')) {
  const links = [...chooser.querySelectorAll('.options a')];
  const show = chosen => {
    for (const link of links) {
      document.getElementById(link.hash.slice(1)).hidden = link !== chosen;
      link === chosen ? link.setAttribute('aria-current', 'true') : link.removeAttribute('aria-current');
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
