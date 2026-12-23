// Ink sets. One set prints everything: the stage, the interface and the sleeve.
// `ui` names the interface surfaces, so each set can keep its text readable.
export const INKS = {
  cobalt: {
    id: 'cobalt', name: 'Cobalt',
    ground: '#2537d1', dark: '#151541', mid: '#4e66ff', bright: '#e5fa52', paper: '#fff5c6', accent: '#98adff',
    ui: { dock: '#2537d1', onDock: '#fff5c6', key: '#e5fa52', onKey: '#151541', desk: '#98adff', onDesk: '#151541' },
  },
  vermilion: {
    id: 'vermilion', name: 'Vermilion',
    ground: '#dc3824', dark: '#361520', mid: '#8e2533', bright: '#ffc13e', paper: '#fff0d4', accent: '#ff7350',
    ui: { dock: '#c22b19', onDock: '#fff0d4', key: '#ffc13e', onKey: '#361520', desk: '#ffc13e', onDesk: '#361520' },
  },
  acid: {
    id: 'acid', name: 'Acid',
    ground: '#cce943', dark: '#252346', mid: '#647e15', bright: '#eaff66', paper: '#fff8d7', accent: '#5847b8',
    ui: { dock: '#cce943', onDock: '#252346', key: '#5847b8', onKey: '#eaff66', desk: '#5847b8', onDesk: '#fff8d7' },
  },
  moss: {
    id: 'moss', name: 'Moss',
    ground: '#0e6b4a', dark: '#0b2a24', mid: '#2aa06b', bright: '#ffa9cf', paper: '#fff0dc', accent: '#f4693c',
    ui: { dock: '#0e6b4a', onDock: '#fff0dc', key: '#ffa9cf', onKey: '#0b2a24', desk: '#ffa9cf', onDesk: '#0b2a24' },
  },
  ultraviolet: {
    id: 'ultraviolet', name: 'Ultraviolet',
    ground: '#5b2bd6', dark: '#1d1040', mid: '#9166ff', bright: '#ff9148', paper: '#ffeedd', accent: '#74e6c0',
    ui: { dock: '#5b2bd6', onDock: '#ffeedd', key: '#ff9148', onKey: '#1d1040', desk: '#74e6c0', onDesk: '#1d1040' },
  },
  nightbus: {
    id: 'nightbus', name: 'Night bus',
    ground: '#0f5e63', dark: '#07191d', mid: '#1f8f8c', bright: '#ffb000', paper: '#ffeccb', accent: '#f0523d',
    ui: { dock: '#0f5e63', onDock: '#ffeccb', key: '#ffb000', onKey: '#07191d', desk: '#ffb000', onDesk: '#07191d' },
  },
  bubblegum: {
    id: 'bubblegum', name: 'Bubblegum',
    ground: '#ff5fa2', dark: '#2a1140', mid: '#b8307f', bright: '#ffe45c', paper: '#fff1ec', accent: '#6fd3e8',
    ui: { dock: '#ff5fa2', onDock: '#2a1140', key: '#2a1140', onKey: '#ffe45c', desk: '#6fd3e8', onDesk: '#2a1140' },
  },
  newsprint: {
    id: 'newsprint', name: 'Newsprint',
    ground: '#cfcabd', dark: '#161514', mid: '#878379', bright: '#ffffff', paper: '#efeadf', accent: '#e2311b',
    ui: { dock: '#cfcabd', onDock: '#161514', key: '#161514', onKey: '#ffffff', desk: '#efeadf', onDesk: '#161514' },
  },
};

export const DEFAULT_INKS = 'cobalt';
const ROLES = ['ground', 'dark', 'mid', 'bright', 'paper', 'accent'];

export function hexToRgb(hex) {
  const value = parseInt(hex.slice(1), 16);
  return [(value >> 16 & 255) / 255, (value >> 8 & 255) / 255, (value & 255) / 255];
}

export function rgbOf(inks) {
  return Object.fromEntries(ROLES.map(role => [role, hexToRgb(inks[role])]));
}

function luminance(hex) {
  const [r, g, b] = hexToRgb(hex).map(c => c <= .04045 ? c / 12.92 : ((c + .055) / 1.055) ** 2.4);
  return .2126 * r + .7152 * g + .0722 * b;
}

export function contrast(first, second) {
  const [low, high] = [luminance(first), luminance(second)].sort((a, b) => a - b);
  return (high + .05) / (low + .05);
}

// The more readable of two inks on a surface.
export function readable(surface, first, second) {
  return contrast(surface, first) >= contrast(surface, second) ? first : second;
}

// Print the interface in an ink set: every surface colour is a custom property on <html>.
export function applyInks(inks, root = document.documentElement) {
  for (const role of ROLES) root.style.setProperty(`--${role}`, inks[role]);
  root.style.setProperty('--dock', inks.ui.dock);
  root.style.setProperty('--on-dock', inks.ui.onDock);
  root.style.setProperty('--key', inks.ui.key);
  root.style.setProperty('--on-key', inks.ui.onKey);
  root.style.setProperty('--desk', inks.ui.desk);
  root.style.setProperty('--on-desk', inks.ui.onDesk);
  root.dataset.inks = inks.id;
}
