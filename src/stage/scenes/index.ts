import type { Kit, Scene } from '../engine';

// energy: how loud a stretch of music it suits, 0 to 1. mood: what it feels like, so two alike do not follow each other.
// light: the colours it opens in. wears: the skins it looks best in; the autopilot leans on these.
export interface SceneEntry {
  id: string; name: string; energy: [number, number]; mood: string[]; light: string; wears: string[];
  // Not good enough to show yet.
  draft?: true;
  load(): Promise<{ default: (kit: Kit) => Scene }>;
}

// With the ones held back; only the filming and measuring tools use this.
export const ALL: SceneEntry[] = [
  { id: 'planet', name: 'Planet', energy: [.15, 1], mood: ['body', 'space'], light: 'heat', wears: ['bare', 'meltdown', 'temple', 'haunted', 'wormhole', 'acid'], load: () => import('./planet') },
  { id: 'fever', name: 'Fever', energy: [.3, 1], mood: ['fall', 'plant'], light: 'acid', wears: ['bare', 'haunted', 'window', 'poster', 'autopsy', 'stadium'], load: () => import('./fever') },
  { id: 'skull', name: 'Skull', energy: [.3, 1], mood: ['face', 'fear'], light: 'infra', wears: ['haunted', 'seance', 'meltdown', 'drowned', 'reactor', 'slaughter', 'curse'], load: () => import('./skull') },
  { id: 'lure', name: 'Lure', energy: [0, .6], mood: ['sea', 'fear'], light: 'deep', wears: ['drowned', 'window', 'bare', 'haunted', 'reactor'], load: () => import('./lure') },
  { id: 'swarm', name: 'Swarm', energy: [.35, 1], mood: ['dust', 'storm'], light: 'black', wears: ['poster', 'acid', 'meltdown', 'north', 'kaleido'], load: () => import('./swarm') },
  { id: 'medusa', name: 'Medusa', energy: [0, .65], mood: ['sea', 'body'], light: 'aurora', wears: ['drowned', 'north', 'seance', 'bare', 'temple'], load: () => import('./medusa') },
  { id: 'throat', name: 'Throat', energy: [.1, .9], mood: ['fall', 'fear', 'body'], light: 'heat', wears: ['bare', 'autopsy', 'north', 'poster', 'heatcam', 'window'], load: () => import('./throat') },
  { id: 'moth', name: 'Moth', energy: [.1, .8], mood: ['dust', 'body'], light: 'silver', wears: ['haunted', 'bare', 'curse', 'runes', 'temple'], load: () => import('./moth') },
  { id: 'sand', name: 'Sand', energy: [.2, .9], mood: ['dust', 'plate'], light: 'gold', wears: ['bare', 'runes', 'afterlife', 'poster'], load: () => import('./sand'), draft: true },
  { id: 'strings', name: 'Strings', energy: [.1, 1], mood: ['face', 'fear', 'wave'], light: 'turns', wears: ['bare', 'haunted', 'meltdown', 'north', 'slaughter', 'reactor', 'autopsy'], load: () => import('./strings') },
  { id: 'cobra', name: 'Cobra', energy: [.15, 1], mood: ['fear', 'face'], light: 'venom', wears: ['bare', 'acid', 'wormhole', 'drowned', 'poster', 'drain', 'temple', 'curse'], load: () => import('./cobra') },
  { id: 'bloom', name: 'Bloom', energy: [.05, .9], mood: ['plant', 'face'], light: 'candy', wears: ['bare', 'haunted', 'acid', 'north', 'wormhole', 'drowned', 'curse'], load: () => import('./bloom') },
  { id: 'dolls', name: 'Dolls', energy: [.05, .85], mood: ['face', 'fear'], light: 'ice', wears: ['haunted', 'bare', 'curse', 'afterlife', 'copper', 'seance'], load: () => import('./dolls') },
  { id: 'crawl', name: 'Crawl', energy: [.15, 1], mood: ['fear', 'body'], light: 'acid', wears: ['bare', 'slaughter', 'infested', 'copper', 'reactor', 'slick'], load: () => import('./crawl') },
  { id: 'vessels', name: 'Heart', energy: [.05, 1], mood: ['body', 'fear'], light: 'heat', wears: ['slaughter', 'bare', 'tissue', 'curse', 'pool', 'autopsy'], load: () => import('./vessels') },
  { id: 'melt', name: 'Melt', energy: [.1, 1], mood: ['face', 'wave'], light: 'black', wears: ['acid', 'meltdown', 'poster', 'bare', 'slick', 'kaleido'], load: () => import('./melt') },
  { id: 'shadows', name: 'Shadows', energy: [.05, .8], mood: ['fear', 'dust'], light: 'gold', wears: ['bare', 'temple', 'haunted', 'pelt', 'runes', 'seance'], load: () => import('./shadows') },
  { id: 'wrath', name: 'Wrath', energy: [.2, 1], mood: ['face', 'fear'], light: 'turns', wears: ['bare', 'temple', 'copper', 'slaughter', 'acid', 'slick'], load: () => import('./wrath') },
  { id: 'mushrooms', name: 'Mushrooms', energy: [.05, .9], mood: ['plant', 'fall'], light: 'candy', wears: ['bare', 'acid', 'pool', 'meltdown', 'haunted', 'slick', 'temple'], load: () => import('./mushrooms') },
  { id: 'carousel', name: 'Carousel', energy: [.1, 1], mood: ['fear', 'fall'], light: 'oil', wears: ['bare', 'window', 'kaleido', 'heatcam', 'poster', 'curse'], load: () => import('./carousel') },
  { id: 'stairs', name: 'Stairs', energy: [.05, 1], mood: ['fall', 'fear'], light: 'infra', wears: ['bare', 'meltdown', 'haunted', 'wormhole', 'curse', 'poster'], load: () => import('./stairs') },
  { id: 'crowd', name: 'Crowd', energy: [.2, 1], mood: ['face', 'fear', 'body'], light: 'acid', wears: ['bare', 'heatcam', 'afterlife', 'poster', 'haunted', 'stadium'], load: () => import('./crowd') },
];
export const SCENES = ALL.filter(scene => !scene.draft);
