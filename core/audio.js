// Playback, live inputs and the analysis that drives the visuals.
//
//   track ─┬─ analysis (before the volume, so a quiet room still gets full visuals)
//          └─ volume ── speakers
//   mic or shared tab ── analysis only
import './beat.js';
import { createEmitter } from './emitter.js';

const Beat = globalThis.WavelineBeat;
const BANDS = 64;
const LOW = 40;
const HIGH = 14000;
const clamp = (value, low, high) => Math.min(high, Math.max(low, value));

// tabVolume: a shared tab goes quiet by itself and is heard through this page instead, so its loudness can be set here.
// computer: another way to hear everything the computer plays, for an app that needs no browser to ask first.
export function createAudio({ tabVolume = false, computer = null } = {}) {
  const { on, emit } = createEmitter();
  let context = null;
  let nodes = null;
  let recording = null;
  let voice = null;
  let position = 0;
  let volume = .75;
  let intent = 0;
  let input = null;
  let pending = null;
  let inputIntent = 0;
  // Beat and tempo.
  const tracker = Beat?.createBeatTracker();
  let beatMemory;
  let beatLoop = 0;
  let beats = 0;
  let lastBeat = -Infinity;
  let liveTempo = null;
  let nextTempo = 0;
  // Smoothed readings.
  const spectrum = new Float32Array(BANDS);
  const levels = { bass: 0, mid: 0, treble: 0, level: 0 };
  let seenBeats = 0;

  function open() {
    if (context) return context;
    const Audio = window.AudioContext || window.webkitAudioContext;
    context = new Audio();
    soundLike('playback');
    // A phone call or another app can take the sound away. The clock then stands still, so the
    // song is paused where it is instead of claiming to play.
    context.addEventListener('statechange', () => {
      if (context?.state === 'interrupted') pause();
    });
    // Hold the frequency resolution steady on high sample-rate audio devices.
    const scale = 2 ** Math.max(0, Math.round(Math.log2(context.sampleRate / 48000)));
    const analyser = (size, smoothing) => {
      const node = context.createAnalyser();
      node.fftSize = size * scale;
      node.smoothingTimeConstant = smoothing;
      return node;
    };
    const track = context.createGain();
    const output = context.createGain();
    // Muting the player also rests the visuals; any other volume leaves them alone.
    const gate = context.createGain();
    const mix = context.createGain();
    const splitter = context.createChannelSplitter(2);
    output.gain.value = volume;
    gate.gain.value = volume > 0 ? 1 : 0;
    track.connect(output).connect(context.destination);
    track.connect(gate).connect(mix);
    const stereo = context.createGain();
    stereo.channelCount = 2;
    stereo.channelCountMode = 'explicit';
    mix.connect(stereo).connect(splitter);
    const beat = analyser(1024, 0);
    const fine = analyser(4096, .55);
    const left = analyser(1024, 0);
    const right = analyser(1024, 0);
    const coarse = analyser(1024, .85);
    splitter.connect(left, 0);
    splitter.connect(right, 1);
    // Keep analysis running without routing it to the speakers.
    const sink = context.createGain();
    sink.gain.value = 0;
    sink.connect(context.destination);
    for (const node of [beat, fine, coarse]) mix.connect(node);
    for (const node of [beat, fine, coarse, left, right]) node.connect(sink);
    nodes = {
      track, output, gate, mix, beat, fine, coarse, left, right,
      beatBins: new Float32Array(beat.frequencyBinCount),
      fineBins: new Float32Array(fine.frequencyBinCount),
      coarseBins: new Uint8Array(coarse.frequencyBinCount),
      pcm: new Float32Array(coarse.fftSize),
      edges: bandEdges(context.sampleRate / fine.fftSize, fine.frequencyBinCount),
    };
    return context;
  }

  // iPhones mute page sound with the ring switch unless the page says that it plays music.
  function soundLike(type) {
    try {
      if (navigator.audioSession) navigator.audioSession.type = type;
    } catch {
      // The switch then decides.
    }
  }

  // Safari only starts sound inside a tap or key press, and by the time a song is decoded that
  // moment is over. So the first one opens the way for everything after it.
  function unlock() {
    if (open().state !== 'running') void context.resume().catch(() => {});
  }

  const active = () => Boolean(voice || input);
  const duration = () => recording?.duration ?? 0;
  const now = () => (voice ? clamp(voice.offset + context.currentTime - voice.started, 0, duration()) : position);

  function halt() {
    intent++;
    if (!voice) return;
    const { source } = voice;
    position = now();
    voice = null;
    source.onended = null;
    source.stop();
    source.disconnect();
  }

  function launch(offset, at = 0) {
    const source = context.createBufferSource();
    source.buffer = recording.buffer;
    source.connect(nodes.track);
    const started = at || context.currentTime;
    voice = { source, offset, started };
    source.onended = () => {
      if (voice?.source !== source) return;
      // The first stretch of a demo can run out while the rest is still being made.
      if (recording.partial) {
        halt();
        recording.waiting = true;
        emit('state');
        return;
      }
      halt();
      position = duration();
      emit('state');
      emit('ended');
    };
    source.start(at, offset);
    if (tracker) resetBeat();
    hear();
  }

  function resetBeat() {
    tracker?.reset();
    beatMemory = undefined;
    liveTempo = null;
    lastBeat = -Infinity;
  }

  function hear() {
    if (!beatLoop && active() && tracker) beatLoop = requestAnimationFrame(listenForBeats);
  }

  function listenForBeats(time) {
    if (!active() || !context) {
      beatLoop = 0;
      return;
    }
    nodes.beat.getFloatFrequencyData(nodes.beatBins);
    const { flux, memory } = Beat.lowBandFlux(nodes.beatBins, context.sampleRate / nodes.beat.fftSize, beatMemory);
    beatMemory = memory;
    if (tracker.push(flux, context.currentTime)) {
      lastBeat = time;
      beats++;
      emit('beat', beats);
    }
    if (time >= nextTempo) {
      const tempo = tracker.tempo(context.currentTime);
      nextTempo = time + 250;
      if (tempo?.bpm !== liveTempo?.bpm) {
        liveTempo = tempo;
        emit('tempo');
      }
    }
    beatLoop = requestAnimationFrame(listenForBeats);
  }

  // `next` is { buffer, duration, partial }. A partial buffer is the opening of a longer track.
  function load(next, { at = 0 } = {}) {
    halt();
    recording = next;
    position = clamp(at, 0, duration());
    resetBeat();
    emit('state');
  }

  // Swap the opening for the finished track without a gap: both hold the same samples.
  function complete(buffer) {
    if (!recording?.partial) return;
    const { waiting } = recording;
    recording = { ...recording, buffer, duration: buffer.duration, partial: false, waiting: false };
    if (voice) {
      const at = context.currentTime + .03;
      const offset = voice.offset + at - voice.started;
      const { source } = voice;
      source.onended = () => source.disconnect();
      source.stop(at);
      const beatState = beatMemory;
      launch(offset, at);
      beatMemory = beatState;
    } else if (waiting) {
      launch(position);
    }
    emit('state');
  }

  async function play() {
    if (!recording || voice) return Boolean(voice);
    const mine = ++intent;
    const audio = open();
    await audio.resume();
    if (mine !== intent || !recording) return false;
    if (input?.mode === 'solo' || pending?.mode === 'solo') stopInput();
    if (position >= duration() - .01) position = 0;
    if (recording.partial && position >= recording.buffer.duration) recording.waiting = true;
    else launch(position);
    emit('state');
    return true;
  }

  function pause() {
    const was = Boolean(voice) || recording?.waiting;
    if (recording) recording.waiting = false;
    halt();
    if (was) emit('state');
  }

  function seek(seconds) {
    if (!recording) return;
    const playing = Boolean(voice) || recording.waiting;
    halt();
    recording.waiting = false;
    position = clamp(seconds, 0, duration());
    const over = position >= duration();
    if (playing && !over) {
      if (recording.partial && position >= recording.buffer.duration) recording.waiting = true;
      else launch(position);
    }
    emit('state');
    // Skipping past the end of a song that plays ends it, like hearing it out.
    if (playing && over) emit('ended');
  }

  // Live inputs: the microphone, another tab's sound, everything the computer plays, or this very tab ('self'), for a player that sits in a frame on
  // this page and keeps its sound to itself. `along` mixes the microphone over a track.
  async function startInput(kind, mode = 'solo') {
    if ((input?.kind === kind && input.mode === mode) || (pending?.kind === kind && pending.mode === mode)) {
      stopInput();
      return null;
    }
    stopInput(false);
    const mine = ++inputIntent;
    pending = { kind, mode };
    emit('input');
    let stream = null;
    let ear = null;
    const end = () => { stream?.getTracks().forEach(track => track.stop()); ear?.stop(); };
    try {
      const audio = open();
      void audio.resume();
      if (kind === 'mic') soundLike('play-and-record');
      const takeOver = tabVolume && Boolean(navigator.mediaDevices.getSupportedConstraints?.().suppressLocalAudioPlayback);
      if (kind === 'computer' && computer) ear = await computer(audio);
      else stream = kind === 'self'
        ? await navigator.mediaDevices.getDisplayMedia({
          video: true, audio: { suppressLocalAudioPlayback: false, echoCancellation: false, noiseSuppression: false, autoGainControl: false },
          preferCurrentTab: true, selfBrowserSurface: 'include', surfaceSwitching: 'exclude', monitorTypeSurfaces: 'exclude',
        })
        : kind === 'computer'
        ? await navigator.mediaDevices.getDisplayMedia({
          video: { displaySurface: 'monitor' }, audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false },
          systemAudio: 'include', monitorTypeSurfaces: 'include', selfBrowserSurface: 'exclude', ...stayHere(),
        })
        : kind === 'tab'
        ? await navigator.mediaDevices.getDisplayMedia({
          video: true, audio: { suppressLocalAudioPlayback: takeOver, ...(takeOver && { echoCancellation: false, noiseSuppression: false, autoGainControl: false }) }, systemAudio: 'include', selfBrowserSurface: 'exclude',
          surfaceSwitching: 'include', ...stayHere(),
        })
        : await navigator.mediaDevices.getUserMedia({
          audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false },
        });
      if (mine !== inputIntent) {
        end();
        return null;
      }
      if (stream && !stream.getAudioTracks().length) throw new DOMException('', 'NoAudioError');
      // Only the sound is wanted, so the picture stops as soon as it arrives.
      const surface = ear ? 'monitor' : stream.getVideoTracks()[0]?.getSettings().displaySurface ?? '';
      stream?.getVideoTracks().forEach(track => track.stop());
      const heard = ear?.node ?? audio.createMediaStreamSource(new MediaStream(stream.getAudioTracks()));
      const node = audio.createGain();
      heard.connect(node).connect(nodes.mix);
      // Only a tab that really went quiet may be played here. A whole screen would hear itself and howl.
      const ours = takeOver && surface === 'browser' && stream.getAudioTracks()[0].getSettings().suppressLocalAudioPlayback === true;
      if (ours) node.connect(nodes.output);
      resetBeat();
      // `lift` undoes a volume that was already turned down before the sound got here, so the picture stays as bright.
      input = { kind, mode, end, node, surface, volume: ours, lift: by => node.gain.setTargetAtTime(by, audio.currentTime, .05) };
      if (mode === 'solo') {
        // Also when it was waiting for the rest of a demo to be made.
        if (recording) recording.waiting = false;
        halt();
      }
      for (const track of stream?.getAudioTracks() ?? []) {
        track.addEventListener('ended', () => {
          if (input?.end !== end) return;
          stopInput();
          emit('lost', kind);
        }, { once: true });
      }
      hear();
      return input;
    } catch (error) {
      end();
      if (mine !== inputIntent) return null;
      soundLike('playback');
      throw error;
    } finally {
      if (mine === inputIntent) {
        pending = null;
        emit('input');
        emit('state');
      }
    }
  }

  function stopInput(tell = true) {
    inputIntent++;
    const had = input || pending;
    if (had?.kind === 'mic') soundLike('playback');
    pending = null;
    if (input) {
      input.node.disconnect();
      input.end();
      input = null;
      resetBeat();
    }
    if (had && tell) {
      emit('input');
      emit('state');
    }
  }

  function setVolume(next) {
    volume = clamp(next, 0, 1);
    if (!context) return;
    nodes.output.gain.setTargetAtTime(volume, context.currentTime, .015);
    nodes.gate.gain.setTargetAtTime(volume > 0 ? 1 : 0, context.currentTime, .015);
  }

  // Fill the stage frame with what is sounding now. Returns false when nothing is.
  function read(frame, time) {
    if (!active() || !context) {
      seenBeats = beats;
      return false;
    }
    const { coarse, coarseBins, fine, fineBins, left, right, pcm, edges } = nodes;
    coarse.getFloatTimeDomainData(pcm);
    // An active input can be genuinely silent while the analysers still hold their decay.
    let peak = 0;
    let power = 0;
    for (const value of pcm) {
      peak = Math.max(peak, Math.abs(value));
      power += value * value;
    }
    const audible = peak >= .0005;
    const stride = pcm.length / frame.wave.length;
    for (let i = 0; i < frame.wave.length; i++) frame.wave[i] = audible ? pcm[Math.floor(i * stride)] : 0;
    if (audible) {
      coarse.getByteFrequencyData(coarseBins);
      fine.getFloatFrequencyData(fineBins);
      left.getFloatTimeDomainData(frame.left);
      right.getFloatTimeDomainData(frame.right);
    } else {
      coarseBins.fill(0);
      fineBins.fill(-Infinity);
      frame.left.fill(0);
      frame.right.fill(0);
    }
    frame.bins.set(coarseBins.subarray(0, frame.bins.length));
    const step = Math.min(.1, frame.dt || 1 / 60);
    const rise = 1 - Math.exp(-step / .018);
    const fall = 1 - Math.exp(-step / .16);
    for (let band = 0; band < BANDS; band++) {
      const target = bandLevel(fineBins, edges, band);
      spectrum[band] += (target - spectrum[band]) * (target > spectrum[band] ? rise : fall);
    }
    frame.spectrum.set(spectrum);
    const targets = {
      bass: average(coarseBins, 0, 24), mid: average(coarseBins, 24, 128), treble: average(coarseBins, 128, 384),
      level: clamp(Math.sqrt(power / pcm.length) * 2.6, 0, 1),
    };
    for (const [name, target] of Object.entries(targets)) {
      levels[name] += (target - levels[name]) * (target > levels[name] ? 1 - Math.exp(-step / .012) : 1 - Math.exp(-step / .12));
      frame[name] = levels[name];
    }
    frame.kick = audible ? Math.exp(-(time - lastBeat) / 170) : 0;
    frame.beat = beats !== seenBeats;
    frame.beats = beats;
    seenBeats = beats;
    return true;
  }

  async function close() {
    halt();
    stopInput();
    cancelAnimationFrame(beatLoop);
    beatLoop = 0;
    const closing = context;
    context = nodes = null;
    await closing?.close().catch(() => {});
  }

  return {
    on, load, complete, play, pause, seek, startInput, stopInput, setVolume, read, close, open, unlock,
    toggle: () => (voice || recording?.waiting ? pause() : play()),
    // What a video clip should hear: the track before the volume knob, plus any live input.
    listenIn(node) {
      open();
      nodes.mix.connect(node);
      return () => {
        try {
          nodes?.mix.disconnect(node);
        } catch {
          // The context can already be closed.
        }
      };
    },
    get context() { return context; },
    get playing() { return Boolean(voice); },
    get waiting() { return Boolean(recording?.waiting); },
    get position() { return now(); },
    get duration() { return duration(); },
    get recording() { return recording; },
    get input() { return input; },
    get pending() { return pending; },
    get active() { return active(); },
    get tempo() { return liveTempo; },
    get lastBeat() { return lastBeat; },
    get volume() { return volume; },
  };
}

// Chrome jumps to the tab that was shared. The picture is here, so stay here.
function stayHere() {
  try {
    const controller = new CaptureController();
    controller.setFocusBehavior('no-focus-change');
    return { controller };
  } catch {
    return {};
  }
}

function average(bins, start, end) {
  let sum = 0;
  for (let i = start; i < end; i++) sum += bins[i];
  return sum / (end - start) / 255;
}

// Edges of 64 bands spaced evenly in pitch, as fractional FFT bins.
export function bandEdges(hzPerBin, count) {
  return Float32Array.from({ length: BANDS + 1 }, (_, i) => Math.min(count - 1, LOW * (HIGH / LOW) ** (i / BANDS) / hzPerBin));
}

// Loudest bin in the band, lifted 3.5 dB an octave so that hats stand as tall as kicks.
export function bandLevel(bins, edges, band) {
  const from = edges[band];
  const to = edges[band + 1];
  let peak = -Infinity;
  if (to - from < 1) {
    // Low bands are narrower than a bin, so read between the two nearest ones.
    const middle = (from + to) / 2;
    const low = Math.floor(middle);
    peak = bins[low] + (bins[low + 1] - bins[low]) * (middle - low);
  } else {
    for (let i = Math.floor(from); i <= Math.floor(to); i++) peak = Math.max(peak, bins[i]);
  }
  if (!Number.isFinite(peak)) return 0;
  const octave = band / BANDS * Math.log2(HIGH / LOW);
  return clamp((peak + octave * 3.5 + 78) / 62, 0, 1);
}
