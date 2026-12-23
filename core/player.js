// One place that knows what is playing: the queue, the audio engine and Spotify's own player.
import { DEMOS, renderDemo } from './demos.js';
import { createEmitter } from './emitter.js';
import { overview } from './peaks.js';

const Beat = globalThis.WavelineBeat;
const channelsOf = buffer => Array.from({ length: buffer.numberOfChannels }, (_, channel) => buffer.getChannelData(channel));
// Firefox empties the arrays it handed out once the buffer plays, so they are asked for when needed.
const hold = record => Object.defineProperty(record, 'channels', { enumerable: true, get: () => channelsOf(record.buffer) });

export function createPlayer({ audio, library }) {
  const { on, emit } = createEmitter();
  // Finished demo renders, so going back to one is instant.
  const rendered = new Map();
  let loaded = null;
  let loading = null;
  let spotify = false;
  // Songs that could not be opened since the last one that could.
  let failures = 0;

  const demoOf = track => DEMOS.find(demo => demo.id === track?.demo);

  function describe(track, buffer) {
    const channels = channelsOf(buffer);
    let tempo = null;
    try {
      tempo = Beat?.analyzeBuffer(channels, buffer.sampleRate) || null;
    } catch {
      // Tempo is an extra; the track still plays without it.
    }
    // A slow, beatless demo still has the tempo it was written in.
    const written = demoOf(track)?.bpm;
    if (!tempo && written) tempo = { bpm: written, confidence: 1 };
    return hold({ track, buffer, tempo, peaks: overview(channels, buffer.length) });
  }

  // `onward` is for a song that came up in its turn: when it cannot be opened, the next one gets a try.
  async function prepare(track, { play = false, at = 0, onward = false } = {}) {
    if (!track) return;
    loading?.abort.abort();
    if (!onward) failures = 0;
    if (loaded?.track.id === track.id && !loading) {
      if (at !== null) audio.seek(at);
      if (play) await start();
      return;
    }
    const abort = new AbortController();
    const mine = { track, abort, play };
    loading = mine;
    loaded = null;
    audio.pause();
    emit('loading', track);
    const fits = () => loading === mine;
    try {
      if (track.demo) {
        await prepareDemo(track, mine, at, fits);
      } else {
        if (!track.file?.size) throw Object.assign(new Error('Empty'), { reason: 'empty' });
        const bytes = await track.file.arrayBuffer().catch(() => {
          throw Object.assign(new Error('Unreadable'), { reason: 'gone' });
        });
        if (!fits()) return;
        const buffer = await audio.open().decodeAudioData(bytes);
        if (!fits()) return;
        if (!buffer.length || !Number.isFinite(buffer.duration)) throw Object.assign(new Error('Empty'), { reason: 'empty' });
        settle(describe(track, buffer), at);
      }
      if (loading === mine) loading = null;
      if (loaded?.track === track && mine.play && !audio.playing) await start();
    } catch (error) {
      if (!fits() || error?.name === 'AbortError') return;
      loading = null;
      failures++;
      const skipped = onward && mine.play && library.hasNext && failures < library.tracks.length;
      emit('error', { track, reason: error?.reason ?? 'decode', skipped });
      if (skipped) library.next({ auto: true });
    }
  }

  function settle(next, at = 0) {
    loaded = next;
    failures = 0;
    library.setDuration(next.track.id, next.buffer.duration);
    audio.load({ buffer: next.buffer, duration: next.buffer.duration, partial: false }, { at });
    emit('ready', loaded);
  }

  async function prepareDemo(track, mine, at, fits) {
    const { demo } = track;
    const seconds = demoOf(track)?.seconds ?? 0;
    if (rendered.has(demo)) {
      settle(describe(track, rendered.get(demo)), at);
      return;
    }
    const buffer = await renderDemo(demo, {
      sampleRate: audio.context?.sampleRate ?? 44100,
      signal: mine.abort.signal,
      onHead(head) {
        // The opening is ready first, so the music starts while the rest is being made.
        if (!fits() || at > 1) return;
        loaded = hold({ track, buffer: head, tempo: { bpm: demoOf(track).bpm, confidence: 1 }, peaks: null, partial: true });
        audio.load({ buffer: head, duration: seconds, partial: true });
        emit('ready', loaded);
        if (mine.play) void start();
      },
    });
    rendered.set(demo, buffer);
    if (rendered.size > 2) rendered.delete(rendered.keys().next().value);
    if (!fits()) return;
    const next = describe(track, buffer);
    if (loaded?.partial) {
      loaded = next;
      library.setDuration(track.id, buffer.duration);
      audio.complete(buffer);
      emit('ready', loaded);
    } else {
      settle(next, at);
    }
  }

  async function start() {
    if (!loaded) {
      if (loading) loading.play = true;
      else if (library.current) await prepare(library.current, { play: true });
      else if (library.tracks.length) library.select(library.tracks[0].id);
      return;
    }
    leaveSpotify();
    try {
      if (await audio.play()) window.dispatchEvent(new Event('waveline:local-play'));
    } catch {
      emit('error', { track: loaded.track, reason: 'playback' });
    }
  }

  function leaveSpotify() {
    if (!spotify) return;
    spotify = false;
    emit('source');
  }

  library.on('current', ({ track, reason }) => {
    if (!track) {
      loading?.abort.abort();
      loading = loaded = null;
      audio.pause();
      audio.load(null);
      emit('ready', null);
      return;
    }
    // Restoring the queue or adding to it does not start the music by itself, and taking the
    // current track out only plays the next one if something was playing.
    const busy = audio.playing || audio.waiting || loading?.play;
    const quiet = ['load', 'add', 'restore'].includes(reason) || (reason === 'remove' && !busy);
    void prepare(track, { play: !quiet || wantsPlay, onward: ['auto', 'next'].includes(reason) });
    wantsPlay = false;
  });
  let wantsPlay = false;

  // Moving through the queue announces a new track by itself; the same one again starts over.
  function go(step) {
    const before = library.current;
    const track = step();
    if (track && track === before) void prepare(track, { play: true });
    return track;
  }

  // Whoever asks for the microphone or a tab has moved on from the song that was still opening.
  audio.on('input', () => {
    if (loading && (audio.pending ?? audio.input)?.mode === 'solo') loading.play = false;
  });

  audio.on('ended', () => {
    if (!go(() => library.next({ auto: true }))) audio.seek(0);
  });

  return {
    on,
    prepare,
    play: start,
    pause: () => {
      if (loading) loading.play = false;
      audio.pause();
    },
    toggle() {
      if (audio.playing || audio.waiting || (loading?.play && !loaded)) this.pause();
      else void start();
    },
    async add(files, { play = false, select = play } = {}) {
      wantsPlay = play;
      const result = await library.add(files, { select });
      const [first] = result.added;
      const again = result.duplicates[0]?.track;
      if (play && !first && again) {
        if (library.current?.id === again.id) void prepare(again, { play: true });
        else library.select(again.id);
      }
      wantsPlay = false;
      return result;
    },
    next: () => go(() => library.next()),
    // The first press goes back to the start of the song, like every player.
    previous() {
      if (audio.position > 3) audio.seek(0);
      else go(() => library.previous());
    },
    useSpotify() {
      audio.pause();
      if (audio.input?.mode === 'solo' || audio.pending?.mode === 'solo') audio.stopInput();
      if (loading) loading.play = false;
      spotify = true;
      emit('source');
    },
    // Opening a file stops when the page is put aside, and does not go on by itself.
    revive() {
      if (loading) void prepare(loading.track, { play: false });
    },
    get loaded() { return loaded; },
    get loading() { return loading; },
    get spotify() { return spotify; },
    // What the stage and the sleeves are drawn from: the measured tempo, or the live one.
    get tempo() {
      return (audio.input?.mode === 'solo' ? null : loaded?.tempo) || (audio.active ? audio.tempo : null);
    },
  };
}
