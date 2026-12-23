// Everything that is not drawn by React: the sound, the queue, the stage and what the listener chose.
import { listen, register } from '@core/actions.js';
import { createAudio } from '@core/audio.js';
import { DEMOS } from '@core/demos.js';
import { createLibrary, filesFromDrop, openStorage, type Track } from '@core/library.js';
import { connectMediaKeys } from '@core/media.js';
import { createPlayer } from '@core/player.js';
import { inksFromImage } from '@core/sleeve/artwork.js';
import { useSyncExternalStore } from 'react';
import { foresee } from './stage/ahead';
import { createEngine, type Engine } from './stage/engine';
import type { Frame } from './stage/frame';
import { createDesk, hearComputer, inApp } from './desk';
import { createSpotify } from './spotify/client';
import { createHere } from './spotify/here';
import type { Choice } from './spotify/types';
import { SPOTIFY_HOMES, SPOTIFY_ID } from './spotify/id';
import { css, LIGHTS, lightFromColours, sample, type Light } from './stage/lights';
import { SCENES } from './stage/scenes';
import { SKINS, type Skin } from './stage/skins';
import { TEXTURES } from './stage/textures';
import { TRAILS } from './stage/trails';
import { keepAwake } from './tv/awake';
import { createDirector, type Director, type Pace } from './tv/director';
import { listenRemote } from './tv/remote';
import { createTrip } from './tv/trip';
import { openSecondScreen, type SecondScreen } from './tv/window';

export const audio = createAudio({ tabVolume: true, computer: hearComputer });
export const library = createLibrary({
  storage: openStorage(),
  demos: DEMOS.map(({ id, title, artist, seconds }) => ({ id, title, artist, album: '', duration: seconds, artwork: '' })),
});
export const player = createPlayer({ audio, library });
export let engine: Engine | null = null;

// ---------- What React watches ----------

let version = 0;
const listeners = new Set<() => void>();
const bump = () => {
  version++;
  for (const listener of listeners) listener();
};
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
};
// Draws the component again whenever something above the frame rate changes.
export const useStudio = () => useSyncExternalStore(subscribe, () => version);

// ---------- Choices that outlast the visit ----------

const KEY = 'waveline.stage';
const DEFAULTS = { scene: SCENES[0].id as string, light: 'heat', texture: 'clean', trail: 'none', intensity: .5, auto: '' as '' | Pace, volume: .8, guided: false, heard: false, held: false, spotify: '', warned: false, company: true, near: 0, listens: false };
export const settings = { ...DEFAULTS };
const ownLight = (id: string) => SCENES.find(scene => scene.id === id)?.light ?? DEFAULTS.light;
try {
  const saved = JSON.parse(localStorage.getItem(KEY) ?? '{}');
  for (const name of Object.keys(DEFAULTS) as (keyof typeof DEFAULTS)[]) {
    if (typeof saved?.[name] === typeof DEFAULTS[name]) (settings as any)[name] = saved[name];
  }
} catch {
  // Unreadable or blocked settings are the same as none.
}
if (!SCENES.some(({ id }) => id === settings.scene)) settings.scene = DEFAULTS.scene;
if (!TEXTURES.some(({ id }) => id === settings.texture)) settings.texture = DEFAULTS.texture;
if (!TRAILS.some(({ id }) => id === settings.trail)) settings.trail = DEFAULTS.trail;
if (!['', 'slow', 'normal', 'quick'].includes(settings.auto)) settings.auto = '';
export function choose<K extends keyof typeof DEFAULTS>(name: K, value: (typeof DEFAULTS)[K]) {
  if (settings[name] === value) return;
  const own = name === 'scene' && ownLight(settings.scene);
  settings[name] = value;
  try {
    localStorage.setItem(KEY, JSON.stringify(settings));
  } catch {
    // The choice then lasts for this visit.
  }
  if (name === 'scene') openScene();
  // Until somebody dresses it, every scene comes in its own colours.
  if (own && settings.light === own && settings.texture === 'clean' && settings.trail === 'none') choose('light', ownLight(settings.scene));
  if (name === 'light') showLight();
  if (name === 'texture' || name === 'trail') dressStage();
  if (name === 'auto') direct();
  if (name === 'intensity') engine?.setIntensity(settings.intensity);
  if (name === 'volume') { audio.setVolume(settings.volume); hereVolume(); }
  if (name === 'held') engine?.setPaused(settings.held);
  if (name === 'company') invite();
  bump();
}
// The first time a scene opens, the graphics driver may need seconds. The old one plays on, so say what is happening.
export let waiting = '';
// What a new scene wears is put on when it is there, not while the old one still plays.
let arriving = '';
function dressStage() {
  if (arriving) return;
  engine?.setTexture(settings.texture);
  engine?.setTrail(settings.trail);
}
function openScene() {
  const id = settings.scene;
  const first = !document.documentElement.dataset.lit;
  if (!first && engine) arriving = id;
  const mark = window.setTimeout(() => { waiting = id; bump(); }, 350);
  const told = window.setTimeout(() => {
    if (!first && panel !== 'look' && !tv.on && !settings.auto) say(`Getting ${SCENES.find(scene => scene.id === id)!.name} ready. Only the first time takes this long.`);
  }, 1200);
  void engine?.setScene(id).catch(() => {}).then(() => {
    clearTimeout(mark);
    clearTimeout(told);
    if (first) document.documentElement.dataset.lit = 'true';
    if (arriving === id) { arriving = ''; showLight(); dressStage(); }
    if (waiting === id) { waiting = ''; bump(); }
  });
}
audio.setVolume(settings.volume);

// ---------- Messages ----------

export interface Note { id: number; text: string; kind: 'note' | 'problem'; action?: { label: string; run(): void } }
export let note: Note | null = null;
let noteTimer = 0;
export function say(text: string, { kind = 'note', action }: Partial<Note> = {}) {
  clearTimeout(noteTimer);
  note = { id: (note?.id ?? 0) + 1, text, kind, action };
  noteTimer = window.setTimeout(hush, kind === 'problem' ? 9000 : 5000);
  bump();
}
export function hush() {
  clearTimeout(noteTimer);
  if (note) { note = null; bump(); }
}

// ---------- Light ----------

let cover: Light | null = null;
export const lights = () => (cover ? [...LIGHTS, cover] : LIGHTS);
export const light = () => lights().find(item => item.id === settings.light) ?? LIGHTS[0];

function showLight() {
  if (arriving) return;
  const now = light();
  engine?.setLight(now);
  now.stops.forEach((stop, i) => document.documentElement.style.setProperty(`--light-${i}`, css(stop)));
}

async function lightFrom(artwork: string, still: () => boolean) {
  const had = cover;
  cover = null;
  if (artwork) {
    try {
      const image = new Image();
      image.src = artwork;
      await image.decode();
      const canvas = Object.assign(document.createElement('canvas'), { width: 64, height: 64 });
      const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
      ctx.drawImage(image, 0, 0, 64, 64);
      if (!still()) return;
      const inks = inksFromImage(ctx.getImageData(0, 0, 64, 64));
      cover = lightFromColours([inks.ground, inks.accent, inks.bright, inks.mid, inks.paper]);
    } catch {
      // A broken picture gives no light.
    }
  }
  if (had !== cover) { showLight(); bump(); }
}
library.on('current', ({ track }: { track: Track | null }) => void lightFrom(track?.artwork ?? '', () => library.current === track));

// ---------- Skins ----------

export const skin = () => SKINS.find(item => item.light === settings.light && item.texture === settings.texture && item.trail === settings.trail) ?? null;
export function wear({ light: next, texture, trail }: Skin) {
  choose('light', next);
  choose('texture', texture);
  choose('trail', trail);
}
export function stepSkin(by: number) {
  const now = skin();
  const at = now ? SKINS.indexOf(now) : -1;
  wear(SKINS[(at + by + SKINS.length) % SKINS.length]);
}

// ---------- Where the sound comes from ----------

// The app hears the whole computer, so there is no tab to choose.
export const canShareTab = !inApp && Boolean(navigator.mediaDevices?.getDisplayMedia) && !/Android|iPhone|iPad|Firefox/i.test(navigator.userAgent)
  && !(/Safari/i.test(navigator.userAgent) && !/Chrome|Chromium|Edg/i.test(navigator.userAgent));

// Chrome can hand over everything the computer plays, on the systems that let it.
export const canHearComputer = inApp || (canShareTab && /Windows|Macintosh|CrOS/.test(navigator.userAgent));

export type Trouble = '' | 'no-sound' | 'no-computer' | 'cancelled' | 'failed' | 'ended';
// What the tab guide should point at, and whether it is open.
export const guide = { open: false, trouble: '' as Trouble };
export function openGuide(trouble: Trouble = '') { Object.assign(guide, { open: true, trouble }); bump(); }
export function closeGuide() { Object.assign(guide, { open: false, trouble: '' }); bump(); }

export async function listenToTab() {
  hush();
  // The picker needs the tap that opened it, so nothing may wait before this.
  try {
    if (await audio.startInput('tab')) {
      closeGuide();
      choose('guided', true);
    }
  } catch (error) {
    const { name } = error as DOMException;
    openGuide(name === 'NoAudioError' ? 'no-sound' : name === 'NotAllowedError' ? 'cancelled' : 'failed');
  }
}
export const askForTab = () => (settings.guided ? void listenToTab() : openGuide());

// Everything the computer plays. The browser asks which screen; the app does not have to ask.
export async function listenToComputer() {
  hush();
  try {
    if (await audio.startInput('computer')) {
      closeGuide();
      if (inApp) choose('listens', true);
    }
  } catch (error) {
    const { name } = error as DOMException;
    if (inApp) say('Waveline can’t hear this computer. Check that a speaker or headphones are connected.', { kind: 'problem', action: { label: 'Try again', run: () => void listenToComputer() } });
    else openGuide(name === 'NoAudioError' ? 'no-computer' : name === 'NotAllowedError' ? 'cancelled' : 'failed');
  }
}
export async function listenToMic() {
  hush();
  try {
    await audio.startInput('mic');
  } catch (error) {
    const { name } = error as DOMException;
    say({
      NotAllowedError: 'The microphone is blocked. Allow it in your browser’s address bar, then try again.',
      NotFoundError: 'No microphone was found. Connect one and try again.',
      NotReadableError: 'Another app is using the microphone. Close it and try again.',
    }[name] ?? 'The microphone could not start. Check it and try again.', { kind: 'problem' });
  }
}
audio.on('lost', (kind: string) => (kind === 'self' ? say('Waveline can’t hear Spotify any more.', { kind: 'problem', action: { label: 'Listen again', run: () => void hear() } }) : kind === 'tab' || kind === 'computer' ? openGuide('ended') : say('The microphone disconnected.', { kind: 'problem' })));

const picker = Object.assign(document.createElement('input'), { type: 'file', multiple: true, accept: 'audio/*,.wav,.mp3,.flac,.ogg,.opus,.m4a,.aac,.aiff,.aif,.mp4,.webm' });
let picking = true;
picker.addEventListener('change', () => {
  const files = [...picker.files ?? []];
  picker.value = '';
  void take(files, picking);
});
export function openFiles(play = true) {
  audio.unlock();
  picking = play;
  picker.click();
}
export async function take(files: File[], play: boolean) {
  if (!files.length) return;
  hush();
  const { added, duplicates, skipped } = await player.add(files, { play: play || !audio.active });
  if (added.length > 1) say(`Added ${added.length} songs.`);
  else if (!added.length && !duplicates.length && skipped.length) {
    say(skipped[0].reason === 'empty' ? `“${skipped[0].name}” is empty.` : 'That is not a song this browser knows. Try MP3, WAV, FLAC, OGG or M4A.', { kind: 'problem' });
  }
}
export function playDemo(id = DEMOS[0].id) {
  audio.unlock();
  const track = library.addDemo(id);
  if (!track) return;
  if (library.current?.id === track.id) void player.play();
  else library.select(track.id);
}

player.on('error', ({ track, reason }: { track: Track; reason: string }) => {
  const name = track.file?.name ?? track.title;
  say({
    empty: `“${name}” is empty.`,
    gone: `“${name}” is no longer where it was. Add it again.`,
    playback: 'The music could not start. Press play again.',
  }[reason] ?? `“${name}” could not be opened. Try it as MP3, WAV or M4A.`, { kind: 'problem' });
});

// ---------- What is on ----------

// 'rest' shows the welcome; 'live' is a tab or the microphone; 'song' is the queue.
export type Source = 'rest' | 'live' | 'song';
let begun = false;
export function source(): Source {
  if (audio.input?.mode === 'solo' || playingHere()) return 'live';
  if (audio.playing || audio.waiting || player.loading?.play) begun = true;
  return begun && library.current ? 'song' : 'rest';
}
export function leave() {
  begun = false;
  leaveTv();
  if (playingHere() && spotify.playing) void spotify.pause();
  hereOn = false;
  if (audio.input) audio.stopInput();
  player.pause();
  bump();
}

// How long a live source has been silent, in seconds, so the page can say so.
export let silent = 0;

// ---------- What Windows says is playing ----------

export const desk = createDesk(another => {
  if (another && audio.input?.kind === 'computer') dressDesk();
  bump();
});
let worn = '';
function dressDesk() {
  const art = audio.input?.kind === 'computer' ? desk.now?.art ?? '' : library.current?.artwork ?? '';
  if (art === worn) return;
  worn = art;
  void lightFrom(art, () => worn === art);
}

// ---------- Spotify ----------

const home = new URL('.', location.href.split(/[?#]/)[0]).href;
export const spotify = createSpotify({ clientId: () => settings.spotify || SPOTIFY_ID, redirectUri: home });
spotify.on('change', () => {
  if (spotify.status === 'off') { here.close(); hereOn = false; }
  bump();
});
spotify.start();
export const spotifyReady = () => Boolean(settings.spotify || (SPOTIFY_ID && SPOTIFY_HOMES.includes(home)));

// Spotify's own player, on this page: no second tab.
let hereOn = false;
let nudge = 0;
export const here = createHere({
  token: () => spotify.accessToken(), volume: () => settings.volume, change: bump,
  // Spotify's player knows at once what changed; the address everything else comes from knows a moment later.
  moved() { clearTimeout(nudge); nudge = window.setTimeout(() => spotify.look(), 250); },
});
export const playingHere = () => hereOn && spotify.status === 'on' && Boolean(here.device);
// The sound arrives as loud as it is played, so a soft evening would dim the picture.
function hereVolume() {
  here.setVolume(settings.volume);
  if (audio.input?.kind === 'self') audio.input.lift(Math.min(6, 1 / Math.max(.05, settings.volume)));
}
export type Pick = Choice;
// What this account is playing on a phone or another computer, which can be brought here.
export const elsewhere = () => (spotify.status === 'on' && spotify.track && spotify.playing && spotify.device?.id && !audio.input && spotify.device.id !== here.device ? { track: spotify.track, device: spotify.device.name } : null);
// What was picked while the page explains what the browser is about to ask.
export const hearing = { open: false, pick: null as Pick | null };
export function closeHearing() { Object.assign(hearing, { open: false, pick: null }); bump(); }
export async function hear() {
  try {
    if (await audio.startInput('self')) { choose('heard', true); hereVolume(); return true; }
  } catch (error) {
    const { name } = error as DOMException;
    say(name === 'NoAudioError' ? 'The sound was left out. Try again and keep “Also share tab audio” on.' : 'Waveline can’t hear Spotify until this tab is shared.', { kind: 'problem', action: { label: 'Try again', run: () => void hear() } });
  }
  return false;
}
const HERE_TROUBLE = {
  '': '', premium: 'Spotify only plays here for Premium accounts.', unsupported: 'This browser can’t run Spotify’s player. Use Chrome or Edge on a computer.', song: 'Spotify could not play that one.',
  login: 'Spotify didn’t accept this login. Disconnect and log in again.', offline: 'Spotify’s player didn’t answer. Try again in a moment.',
};
// Runs inside a tap: the browser's own question and the first sound both need it.
export async function playSpotify(pick: Pick, told = settings.heard) {
  hush();
  here.touch();
  if (audio.input?.kind !== 'self' && !told) { Object.assign(hearing, { open: true, pick }); bump(); return; }
  if (audio.input?.kind !== 'self') await hear();
  Object.assign(hearing, { open: false, pick: null });
  player.pause();
  const device = await here.open();
  here.touch();
  if (device && await spotify.playOn(device, pick)) hereOn = true;
  else say(HERE_TROUBLE[here.problem] || 'Spotify could not start that. Try again.', { kind: 'problem' });
  bump();
}
export const logIn = () => void spotify.signIn().catch(() => openConnect());
export const connect = { open: false };
export function openConnect() { closeGuide(); connect.open = true; bump(); }
export function closeConnect() { connect.open = false; bump(); }
// Coming back from Spotify's own page.
if (/[?&](?:code|error)=/.test(location.search) && /[?&]state=/.test(location.search)) {
  void spotify.finishSignIn().then(done => {
    if (!done) openConnect();
    else { spotify.start(); show('spotify'); }
  });
}

// ---------- One place that knows what is on ----------

export interface Item { id: string; title: string; artist: string; art: string; url: string; seconds: number }
export interface On {
  // 'spotify': a shared tab, and Spotify says what plays in it. 'tab' and 'mic': heard, but nothing is known about it.
  kind: 'song' | 'spotify' | 'tab' | 'computer' | 'mic';
  item: Item | null; playing: boolean;
  position(): number;
  seek: ((seconds: number) => void) | null; toggle: (() => void) | null; next: (() => void) | null; previous: (() => void) | null;
  // Who sets the loudness, and how loud it is now. null means nobody here can.
  volume: { value: number; set(value: number): void } | null;
}
const item = (track: NonNullable<typeof spotify.track>): Item => ({
  id: track.id, title: track.title, artist: track.artists.join(', '), url: track.url, seconds: track.duration,
  art: [...track.artwork].sort((a, b) => a.width - b.width).find(({ width }) => width >= 96)?.url ?? track.artwork[0]?.url ?? '',
});
const loudness = { get value() { return settings.volume; }, set: (value: number) => choose('volume', value) };
export function on(): On | null {
  const from = source();
  if (from === 'rest') return null;
  if (from === 'song') {
    const { current } = library;
    return {
      kind: 'song', playing: audio.playing || audio.waiting || Boolean(player.loading?.play), position: () => audio.position,
      item: current && { id: current.id, title: current.title, artist: current.artist, art: current.artwork, url: '', seconds: audio.duration || current.duration },
      seek: seconds => audio.seek(seconds), toggle: () => player.toggle(), next: () => player.next(), previous: () => player.previous(), volume: loudness,
    };
  }
  const { input } = audio;
  // As with Spotify below: a song that is paused is not what is heard now, unless nothing is.
  if (input?.kind === 'computer' && desk.now && (desk.now.playing || silent > 1.5)) {
    const { id, title, artist, art, duration, playing, toggles, next, previous, seeks } = desk.now;
    return {
      kind: 'computer', item: { id, title, artist, art, url: '', seconds: duration }, playing, position: desk.position, volume: null,
      seek: seeks && duration ? seconds => desk.press('seek', seconds) : null, toggle: toggles ? () => desk.press('toggle') : null,
      next: next ? () => desk.press('next') : null, previous: previous ? () => desk.press('previous') : null,
    };
  }
  const kind = input?.kind === 'mic' ? 'mic' : input?.surface === 'monitor' ? 'computer' : 'tab';
  // Browsers do not say which page a shared tab shows. If Spotify says it is playing, or it is paused and the tab
  // is silent as well, the tab is Spotify's. If Spotify is paused and there is sound, it is something else.
  const ours = playingHere();
  const known = ours ? spotify.track : kind !== 'mic' && spotify.status === 'on' && spotify.track && (spotify.playing || silent > 1.5);
  if (!known) return { kind, item: null, playing: silent < 3, position: () => 0, seek: null, toggle: null, next: null, previous: null, volume: input?.volume ? loudness : null };
  const { can, device } = spotify;
  return {
    kind: 'spotify', item: item(spotify.track!), playing: spotify.playing, position: () => spotify.position(),
    seek: can.seek ? seconds => void spotify.seek(seconds) : null,
    toggle: can.play || can.pause ? () => void spotify.toggle() : null,
    next: can.next ? () => void spotify.next() : null, previous: can.previous ? () => void spotify.previous() : null,
    volume: ours || input?.volume ? loudness : can.volume && device?.volume != null ? { value: device.volume, set: value => void spotify.setVolume(value) } : null,
  };
}
export const upNext = (): Item[] => spotify.queue.map(item);

// ---------- What is coming ----------

// A file is read to its end while it plays. Anything else can only be listened to as it comes, and nothing about what
// somebody plays from Spotify is kept.
let read = { id: '', drops: [] as number[] };
let reading = 0;
player.on('ready', (loaded: typeof player.loaded) => {
  const mine = ++reading;
  if (!loaded || loaded.partial) return;
  const { id } = loaded.track;
  if (read.id === id) return;
  void foresee(loaded.channels, loaded.buffer.sampleRate, () => mine !== reading).then(drops => {
    if (mine !== reading) return;
    read = { id, drops };
    bump();
  });
});
export function drops(): number[] {
  return source() === 'song' && read.id === library.current?.id ? read.drops : [];
}
function ahead() {
  const list = drops();
  if (!list.length) return Infinity;
  const at = audio.position;
  for (const drop of list) if (drop > at) return drop - at;
  return Infinity;
}

// ---------- Autopilot and TV mode ----------

let director: Director | null = null;
function direct() {
  const pace = trip?.pace || settings.auto || (tv.on ? 'normal' : '');
  if (!pace) { director = null; return; }
  if (director) { director.setPace(pace); return; }
  const worn: string[] = [];
  director = createDirector({
    scenes: SCENES.map(({ id, energy, mood }) => ({ id, energy, mood })), looks: SKINS.map(({ id }) => id),
    initialScene: settings.scene, initialLook: skin()?.id, pace,
    onScene(id) { choose('scene', id); dress(); },
    onLook: () => dress(),
  });
  // Usually one of the skins the scene looks best in, now and then a wild card, never one worn lately.
  function dress() {
    const wears = SCENES.find(({ id }) => id === settings.scene)!.wears;
    const fresh = (Math.random() < .72 ? wears : SKINS.map(({ id }) => id)).filter(id => !worn.includes(id) && id !== skin()?.id);
    const next = SKINS.find(({ id }) => id === fresh[Math.floor(Math.random() * fresh.length)]);
    if (!next) return;
    worn.push(next.id);
    if (worn.length > 6) worn.shift();
    wear(next);
  }
}

// Somebody else is only ever in the room when it is dark.
const invite = () => engine?.setCompany(settings.company && (tv.on || Boolean(tv.screen)));

export let trip: ReturnType<typeof createTrip> | null = null;
let wished = 0;
export function startTrip(minutes: number) {
  wished = minutes;
  if (!tv.on) enterTv();
  if (!tv.on) return;
  wished = 0;
  trip = createTrip(minutes);
  // It begins where it will end.
  choose('scene', DEFAULTS.scene);
  direct();
  bump();
}
export function endTrip() {
  if (!trip) return;
  trip = null;
  engine?.setDeep(0);
  direct();
  bump();
}

export const tv = { on: false, screen: null as SecondScreen | null };
let endTv: (() => void)[] = [];
// Asked once, before a dark room is filled with this for the first time.
export const warning = { before: '' as '' | 'tv' | 'screen' };
export function warn(before: typeof warning.before) { warning.before = before; bump(); }
export function stayLight() { wished = 0; warn(''); }
export function goDark() {
  const before = warning.before;
  choose('warned', true);
  warn('');
  if (before === 'tv' && wished) startTrip(wished); else if (before === 'tv') enterTv(); else if (before === 'screen') void otherScreen();
}
export function enterTv() {
  if (tv.on) return;
  if (!settings.warned) { warn('tv'); return; }
  tv.on = true;
  panel = '';
  hush();
  const full = document.documentElement.requestFullscreen?.({ navigationUI: 'hide' }).catch(() => {});
  const left = () => { if (!document.fullscreenElement) leaveTv(); };
  void full?.then(() => { if (tv.on && document.fullscreenElement) document.addEventListener('fullscreenchange', left); });
  const louder = (by: number) => { const volume = on()?.volume; if (volume) volume.set(Math.min(1, Math.max(0, volume.value + by))); };
  endTv = [
    () => document.removeEventListener('fullscreenchange', left),
    keepAwake(),
    listenRemote({
      sceneNext: () => (director?.skip() ?? stepScene(1)), scenePrev: () => stepScene(-1), lookNext: () => stepSkin(1), lookPrev: () => stepSkin(-1),
      playPause: () => (on()?.toggle ?? (() => {}))(), next: () => on()?.next?.(), previous: () => on()?.previous?.(),
      volumeUp: () => louder(.05), volumeDown: () => louder(-.05), hold: () => director?.hold(!director.held), leave: leaveTv,
    }),
  ];
  invite();
  direct();
  bump();
}
export function leaveTv() {
  if (!tv.on) return;
  tv.on = false;
  endTrip();
  invite();
  for (const end of endTv) end();
  endTv = [];
  if (document.fullscreenElement) void document.exitFullscreen().catch(() => {});
  direct();
  bump();
}
export async function otherScreen() {
  if (tv.screen) { tv.screen.close(); return; }
  if (!settings.warned) { warn('screen'); return; }
  const result = await openSecondScreen(engine!.canvas, { onClose: () => { tv.screen = null; invite(); direct(); bump(); } });
  if (!result.ok) { say(result.message, { kind: 'problem' }); return; }
  tv.screen = result.screen;
  invite();
  say('Drag that window to your TV, then press F in it to fill the screen.');
  bump();
}

// Strobing is a choice for this visit only: it is off again every time the page opens.
export let strobe = false;
export function setStrobe(next: boolean) { strobe = next; engine?.setStrobe(next); bump(); }

for (const name of ['state', 'input', 'tempo']) audio.on(name, bump);
if (inApp) audio.on('input', dressDesk);
for (const name of ['loading', 'ready', 'source']) player.on(name, bump);
for (const name of ['change', 'current', 'mode']) library.on(name, bump);
audio.on('state', () => { if (audio.active) engine?.flash(source() === 'live' ? 1.4 : .9); });

// ---------- The stage ----------

export function mountStage(canvas: HTMLCanvasElement) {
  engine ??= createEngine(canvas, (frame, now) => audio.read(frame, now), SCENES, { near: settings.near, closer: level => choose('near', level) });
  engine.setAhead(ahead);
  invite();
  engine.setInstant(matchMedia('(prefers-reduced-motion: reduce)').matches);
  engine.setIntensity(settings.intensity);
  engine.setPaused(settings.held);
  engine.setTexture(settings.texture);
  engine.setTrail(settings.trail);
  showLight();
  direct();
  openScene();
  let shown = 0;
  let song = '';
  const off = engine.onFrame((frame: Frame, now: number) => {
    const was = silent;
    silent = audio.input?.mode === 'solo' && frame.level < .004 ? silent + frame.dt : 0;
    if (was < 3 !== silent < 3 || was < 1.5 !== silent < 1.5) bump();
    // The interface takes on the colour of what is heard, a dozen times a second.
    if (now - shown > 80) {
      shown = now;
      const root = document.documentElement.style;
      root.setProperty('--now', css(sample(engine!, frame.centre)));
      root.setProperty('--loud', frame.signal ? frame.level.toFixed(2) : '0');
    }
    if (trip && !settings.held && frame.signal && silent < 5) {
      const { pace, left } = trip;
      const goes = trip.update(frame.dt);
      engine!.setDeep(trip.depth);
      if (!goes) { endTrip(); choose('scene', DEFAULTS.scene); } else { if (trip.pace !== pace) direct(); if (trip.left !== left) bump(); }
    }
    if (director && !settings.held) {
      const now = source() === 'song' ? library.current?.id : desk.now?.id ?? spotify.track?.id;
      if (now && now !== song) { if (song) director.songChanged(); song = now; }
      director.update(frame, frame.dt);
    }
  });
  engine.start();
  return () => { off(); engine?.stop(); };
}

export function stepScene(by: number) {
  const at = SCENES.findIndex(scene => scene.id === settings.scene);
  choose('scene', SCENES[(at + by + SCENES.length) % SCENES.length].id);
}
export async function toggleFull() {
  try {
    if (document.fullscreenElement) await document.exitFullscreen();
    else await document.documentElement.requestFullscreen({ navigationUI: 'hide' });
  } catch {
    say('This browser does not offer full screen for pages.');
  }
}

// ---------- Panels ----------

export type Panel = '' | 'queue' | 'look' | 'keys' | 'spotify';
export let panel: Panel = '';
export function show(next: Panel) {
  panel = panel === next ? '' : next;
  // So that the first song starts at once.
  if (panel === 'spotify' && spotify.status === 'on') void here.open();
  bump();
}

const skipBy = (seconds: number) => { const now = on(); if (now?.seek) now.seek(Math.max(0, now.position() + seconds)); };
const loudBy = (by: number) => { const volume = on()?.volume; if (volume) volume.set(Math.min(1, Math.max(0, volume.value + by))); };

register(
  { id: 'play', label: 'Play or pause', group: 'Music', keys: ['Space', 'K'], run: () => { const now = on(); if (now?.toggle) now.toggle(); else if (audio.input) leave(); else player.toggle(); } },
  { id: 'next', label: 'Next song', group: 'Music', keys: ['Shift+ArrowRight', 'N'], run: () => (on()?.next ?? (() => player.next()))() },
  { id: 'previous', label: 'Previous song', group: 'Music', keys: ['Shift+ArrowLeft'], run: () => (on()?.previous ?? (() => player.previous()))() },
  { id: 'forward', label: 'Ten seconds on', group: 'Music', keys: ['ArrowRight'], repeat: true, enabled: () => !tv.on, run: () => skipBy(10) },
  { id: 'back', label: 'Ten seconds back', group: 'Music', keys: ['ArrowLeft'], repeat: true, enabled: () => !tv.on, run: () => skipBy(-10) },
  { id: 'louder', label: 'Louder', group: 'Music', keys: ['ArrowUp'], repeat: true, enabled: () => !tv.on, run: () => loudBy(.05) },
  { id: 'quieter', label: 'Quieter', group: 'Music', keys: ['ArrowDown'], repeat: true, enabled: () => !tv.on, run: () => loudBy(-.05) },
  { id: 'add', label: 'Add songs', group: 'Music', keys: ['A'], run: () => openFiles(false) },
  inApp
    ? { id: 'tab', label: 'Listen to this computer', group: 'Music', keys: ['T'], run: () => void listenToComputer() }
    : { id: 'tab', label: 'Listen to a tab', group: 'Music', keys: ['T'], enabled: () => canShareTab, run: askForTab },
  { id: 'scene-next', label: 'Next scene', group: 'Stage', keys: ['V', ']'], run: () => stepScene(1) },
  { id: 'scene-back', label: 'Previous scene', group: 'Stage', keys: ['Shift+V', '['], run: () => stepScene(-1) },
  ...SCENES.map(({ id, name }, i) => ({ id: `scene-${id}`, label: name, group: 'Scenes', keys: i < 9 ? [String(i + 1)] : undefined, run: () => choose('scene', id) })),
  { id: 'skin-next', label: 'Next skin', group: 'Stage', keys: ['S'], run: () => stepSkin(1) },
  { id: 'skin-back', label: 'Previous skin', group: 'Stage', keys: ['Shift+S'], run: () => stepSkin(-1) },
  { id: 'tv', label: 'TV mode', group: 'Stage', keys: ['M'], run: () => (tv.on ? leaveTv() : enterTv()) },
  { id: 'hold', label: 'Hold the picture still', group: 'Stage', keys: ['H'], run: () => choose('held', !settings.held) },
  { id: 'full', label: 'Full screen', group: 'Stage', keys: ['F'], run: () => void toggleFull() },
  { id: 'queue', label: 'Queue', group: 'Open', keys: ['Q'], run: () => show('queue') },
  { id: 'look', label: 'Scenes and skins', group: 'Open', keys: ['L'], run: () => show('look') },
  { id: 'keys', label: 'Shortcuts', group: 'Open', keys: ['?'], run: () => show('keys') },
  { id: 'close', label: 'Close', group: 'Open', keys: ['Escape'], modal: true, run: () => { if (warning.before) stayLight(); else if (tv.on) leaveTv(); else if (connect.open) closeConnect(); else if (hearing.open) closeHearing(); else if (guide.open) closeGuide(); else if (panel) show(panel); } },
);
listen();
connectMediaKeys({ audio, player, library });
void library.ready.then(() => {
  if (!library.tracks.length) DEMOS.forEach(({ id }) => library.addDemo(id));
  document.documentElement.dataset.ready = 'true';
  bump();
  // Somebody who opened the app to see the music has already said so once.
  if (inApp && settings.listens) void listenToComputer();
});
window.addEventListener('pagehide', () => { engine?.stop(); void library.flush(); void audio.close(); });
window.addEventListener('pageshow', event => { if (event.persisted) { engine?.start(); player.revive(); } });

export { inApp, filesFromDrop, DEMOS, SCENES, SKINS, TEXTURES, TRAILS };
