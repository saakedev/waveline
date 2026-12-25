// The guides are plain pages. This decides which buttons fit the device before anything is drawn, lets the planet
// move once the words are there, and sends the page to a computer. It counts nothing; that is count.js.

// What this browser can share, said the way the start page says it.
(function () {
  var page = document.documentElement, is = function (names) { return names.test(navigator.userAgent); };
  var tabs = !!(navigator.mediaDevices && navigator.mediaDevices.getDisplayMedia) && is(/Chrom|Edg/) && !is(/Android|iPhone|iPad|Firefox/);
  page.toggleAttribute('data-tabs', tabs);
  page.toggleAttribute('data-windows', is(/Windows/));
  // An iPad calls itself a Mac too. It has a screen to touch, and no Mac has one.
  page.toggleAttribute('data-mac', is(/Macintosh/) && !(navigator.maxTouchPoints > 1));
})();

document.addEventListener('DOMContentLoaded', function () {
  var film = document.querySelector('.stage video'), hold = document.querySelector('.hold');
  if (film) {
    // Nobody is made to watch: the button stops it, and it rests when the words cover it or the tab is away.
    // Whoever asked their browser to save data gets the still picture, and the film only when they press for it.
    var held = !!(navigator.connection && navigator.connection.saveData), near = new Set();
    var go = function () {
      if (held || !near.size || document.hidden) return film.pause();
      var began = film.play();
      if (began) began.catch(function () {});
    };
    film.addEventListener('playing', function () { film.setAttribute('data-on', ''); });
    var seen = new IntersectionObserver(function (all) {
      all.forEach(function (one) { one.isIntersecting ? near.add(one.target) : near.delete(one.target); });
      if (document.readyState === 'complete') go();
    });
    document.querySelectorAll('.top, .end').forEach(function (part) { seen.observe(part); });
    // The words and the still picture come first; the film is fetched after them.
    addEventListener('load', go);
    document.addEventListener('visibilitychange', go);
    if (hold) {
      hold.hidden = false;
      hold.setAttribute('aria-pressed', held);
      hold.addEventListener('click', function () {
        held = !held;
        hold.setAttribute('aria-pressed', held);
        go();
      });
    }
  }
  // A phone can't run the app, but it can hand this page to the computer that can. Where a page can neither share nor
  // copy, the link is left to do what it says: it opens a letter to oneself.
  document.querySelectorAll('[data-do=send]').forEach(function (button) {
    button.addEventListener('click', function (event) {
      if (!navigator.share && !navigator.clipboard) return;
      event.preventDefault();
      var said = button.querySelector('[data-send]') || button;
      var copy = function () {
        var wrote = navigator.clipboard ? navigator.clipboard.writeText(location.href) : Promise.reject();
        wrote.then(function () { said.textContent = 'Copied. Paste it to yourself.'; }, function () { said.textContent = 'Open wavelineapp.com on your PC.'; });
      };
      if (!navigator.share) return copy();
      navigator.share({ title: document.title, text: 'The music visualizer for my PC', url: location.href }).catch(function (why) {
        // They looked at it and chose nothing.
        if (!why || why.name !== 'AbortError') copy();
      });
    });
  });
});
