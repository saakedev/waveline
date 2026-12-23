// Everything the listener can do, in one list: buttons, shortcuts and the help sheet all read it.
const actions = new Map();
const byKey = new Map();

// Keys are written the way they are pressed: 'Space', 'K', 'ArrowRight', 'Shift+ArrowRight', '?'.
export function register(...list) {
  for (const action of list) {
    actions.set(action.id, action);
    for (const key of action.keys ?? []) byKey.set(key.toLowerCase(), action);
  }
}

export function run(id, event) {
  const action = actions.get(id);
  if (!action || action.enabled?.() === false) return false;
  action.run(event);
  return true;
}

export const listActions = () => [...actions.values()];

// Fields and sliders keep the keys they already use.
function busy(target, key) {
  if (!target?.matches) return false;
  if (target.matches('input:not([type="range"], [type="checkbox"], [type="radio"], [type="button"]), textarea, select, [contenteditable="true"]')) return true;
  if (target.matches('input[type="range"]')) return /^(?:arrow|page|home|end)/.test(key);
  if (target.matches('input[type="radio"]')) return /^(?:arrow| |space)/.test(key);
  return key === 'space' && target.matches('button, a[href], summary, input');
}

export function nameOf(event) {
  // Filling in a form by itself sends key events without a key.
  const typed = event.key ?? '';
  // On a Cyrillic, Greek or Hindi keyboard the letters go by their place.
  const letter = /^Key([A-Z])$/.exec(event.code ?? '');
  const key = typed === ' ' ? 'space' : (letter && !/^[\0-\x7f]/.test(typed) ? letter[1] : typed).toLowerCase();
  // Shift is already part of what a printed character such as ? is.
  return event.shiftKey && (key.length > 1 || /[a-z]/.test(key)) ? `shift+${key}` : key;
}

export function listen(target = document) {
  // A click leaves the focus on a button, but Space should still play and pause after it.
  // Reached with the keyboard, the same button keeps its Space.
  let clicked = null;
  let taken = false;
  target.addEventListener('pointerdown', event => {
    clicked = event.target.closest?.('button, a[href]') ?? null;
  });
  target.addEventListener('focusin', event => {
    if (event.target !== clicked) clicked = null;
  });
  target.addEventListener('keyup', event => {
    // Firefox presses the button on this event.
    if (event.key === ' ' && taken) event.preventDefault();
    taken = false;
  });
  target.addEventListener('keydown', event => {
    if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey || event.isComposing) return;
    const key = nameOf(event);
    const action = byKey.get(key);
    const free = key === 'space' && clicked && event.target === clicked;
    if (!action || (!free && busy(event.target, key.replace('shift+', '')))) return;
    // Behind an open dialog nothing should move, except for the key that closes it.
    if (!action.modal && document.querySelector('dialog[open]')) return;
    if (event.repeat && !action.repeat) {
      if (taken) event.preventDefault();
      return;
    }
    if (!run(action.id, event)) return;
    event.preventDefault();
    taken = key === 'space';
  });
}
