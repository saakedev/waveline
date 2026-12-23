'use strict';

// Beat and tempo detection for Waveline.
// Onsets come from rises in low-band (kick and bass) energy. Tempo comes from the
// autocorrelation of that onset envelope, weighted gently toward common tempos so
// half- and double-time readings lose to the musically likely one. Every function
// here works on plain numbers so it runs in the page and in Node tests alike.
(function (root) {
  const MIN_BPM = 60;
  const MAX_BPM = 190;
  // Below this normalised autocorrelation the pulse is too weak to call a tempo.
  const MIN_CONFIDENCE = 0.3;
  // How strong the half period must be, relative to the chosen one, to win.
  const HALF_RATIO = 0.8;
  const LOW_HZ = 30;
  const HIGH_HZ = 160;

  function smooth(values) {
    const out = new Float64Array(values.length);
    for (let i = 0; i < values.length; i++) {
      const previous = values[i - 1] ?? values[i];
      const next = values[i + 1] ?? values[i];
      out[i] = .25 * previous + .5 * values[i] + .25 * next;
    }
    return out;
  }

  // Estimate tempo from an onset-strength envelope sampled `rate` times a second.
  // Returns { bpm, confidence } or null when there is no clear, steady pulse.
  function estimateTempo(envelope, rate, options = {}) {
    const minBpm = options.minBpm ?? MIN_BPM;
    const maxBpm = options.maxBpm ?? MAX_BPM;
    const minConfidence = options.minConfidence ?? MIN_CONFIDENCE;
    const n = envelope.length;
    const minLag = Math.max(1, Math.floor(rate * 60 / maxBpm));
    const maxLag = Math.ceil(rate * 60 / minBpm);
    if (n < Math.max(rate * 4, maxLag * 3)) return null;

    let peak = 0;
    for (const value of envelope) peak = Math.max(peak, value);
    // A steady tone or near-silence has no onsets worth measuring.
    if (peak < (options.floor ?? 0.1)) return null;

    const x = smooth(envelope);
    let mean = 0;
    for (const value of x) mean += value;
    mean /= n;
    let energy = 0;
    for (let i = 0; i < n; i++) {
      x[i] -= mean;
      energy += x[i] * x[i];
    }
    if (energy <= 1e-12) return null;

    const correlation = new Float64Array(maxLag + 2);
    for (let lag = minLag - 1; lag <= maxLag + 1; lag++) {
      if (lag < 1) continue;
      let sum = 0;
      for (let i = 0; i + lag < n; i++) sum += x[i] * x[i + lag];
      // Unbiased estimate, normalised so lag 0 would be 1.
      correlation[lag] = (sum / (n - lag)) / (energy / n);
    }

    let best = -1;
    let bestScore = -Infinity;
    for (let lag = minLag; lag <= maxLag; lag++) {
      const r = correlation[lag];
      // Only local maxima are candidate periods.
      if (r < correlation[lag - 1] || r < correlation[lag + 1]) continue;
      const bpm = 60 * rate / lag;
      const octaves = Math.log2(bpm / 120);
      const score = r * Math.exp(-.5 * (octaves / 1.1) ** 2);
      if (score > bestScore) {
        bestScore = score;
        best = lag;
      }
    }
    if (best < 0) return null;

    // A steady beat correlates just as well at twice its period, and the prior
    // can't tell 87 from 174. When the half period is nearly as strong, the
    // pulse really is there, so take the faster reading.
    let half = -1;
    for (let lag = Math.max(minLag, Math.floor(best / 2) - 1); lag <= Math.min(maxLag, Math.ceil(best / 2) + 1); lag++) {
      if (correlation[lag] < correlation[lag - 1] || correlation[lag] < correlation[lag + 1]) continue;
      if (half < 0 || correlation[lag] > correlation[half]) half = lag;
    }
    if (half > 0 && correlation[half] >= HALF_RATIO * correlation[best]) best = half;

    // Confidence is how far the chosen period stands above the typical lag. A real
    // pulse swings between strong peaks and near-zero troughs; ripple and drift
    // stay flat across lags.
    const typical = Array.from(correlation.subarray(minLag, maxLag + 1)).sort((x, y) => x - y);
    const confidence = Math.min(1, correlation[best] - typical[Math.floor(typical.length / 2)]);
    if (!(confidence >= minConfidence)) return null;
    // Parabolic interpolation gives sub-sample resolution on the period.
    const left = correlation[best - 1];
    const right = correlation[best + 1];
    const bend = left - 2 * correlation[best] + right;
    const shift = bend < 0 ? Math.max(-.5, Math.min(.5, .5 * (left - right) / bend)) : 0;
    const bpm = 60 * rate / (best + shift);
    return { bpm: Math.round(bpm * 10) / 10, confidence: Math.round(confidence * 100) / 100 };
  }

  // Tempo of a decoded track: low-pass the mono mix, take frame energy, then
  // measure rises in compressed energy as onset strength.
  function analyzeBuffer(channels, sampleRate, options = {}) {
    const rate = options.rate ?? 100;
    const hop = Math.max(1, Math.round(sampleRate / rate));
    const length = channels[0]?.length ?? 0;
    const frames = Math.floor(length / hop);
    if (frames < 2) return null;
    const pole = Math.exp(-2 * Math.PI * HIGH_HZ / sampleRate);
    // Energy follower around 15 Hz: smooth enough to drop the ripple of a steady
    // low note, fast enough to keep a kick's attack inside one or two frames.
    const follow = 1 - Math.exp(-2 * Math.PI * 15 / sampleRate);
    const gain = 1 / channels.length;
    let a = 0;
    let b = 0;
    let e1 = 0;
    let e2 = 0;
    let previous = 0;
    const envelope = new Float64Array(frames);
    for (let frame = 0; frame < frames; frame++) {
      for (let i = frame * hop, end = i + hop; i < end; i++) {
        let sample = 0;
        for (const pcm of channels) sample += pcm[i];
        // Two cascaded one-pole low-pass stages keep the kick and bass region.
        a += (1 - pole) * (sample * gain - a);
        b += (1 - pole) * (a - b);
        e1 += follow * (b * b - e1);
        e2 += follow * (e1 - e2);
      }
      const compressed = Math.log1p(1e4 * e2);
      envelope[frame] = frame ? Math.max(0, compressed - previous) : 0;
      previous = compressed;
    }
    return estimateTempo(envelope, rate, options);
  }

  // Positive change in compressed low-band magnitude between two analyser frames.
  // `decibels` is AnalyserNode.getFloatFrequencyData output; `memory` keeps the
  // previous frame and is created on the first call.
  function lowBandFlux(decibels, binHz, memory) {
    const first = Math.max(1, Math.floor(LOW_HZ / binHz));
    const last = Math.max(first, Math.min(decibels.length - 1, Math.round(HIGH_HZ / binHz)));
    const state = memory || { previous: new Float64Array(last - first + 1), primed: false };
    if (state.previous.length !== last - first + 1) {
      state.previous = new Float64Array(last - first + 1);
      state.primed = false;
    }
    let flux = 0;
    for (let bin = first; bin <= last; bin++) {
      const db = decibels[bin];
      const magnitude = Number.isFinite(db) ? 10 ** (db / 20) : 0;
      const value = Math.log1p(1000 * magnitude);
      const index = bin - first;
      if (state.primed) flux += Math.max(0, value - state.previous[index]);
      state.previous[index] = value;
    }
    state.primed = true;
    return { flux, memory: state };
  }

  // Live tracker: feed one onset strength per animation frame with a time in
  // seconds. It resamples onto a fixed grid, flags onsets with an adaptive
  // threshold and reports a tempo once the pulse is steady.
  function createBeatTracker(options = {}) {
    const rate = options.rate ?? 50;
    const history = Math.round(rate * (options.historySeconds ?? 8));
    const minGap = options.minGap ?? .25;
    const envelope = new Float64Array(history);
    const recent = [];
    let filled = 0;
    let head = 0;
    let slot = -1;
    let slotValue = 0;
    let lastTime = -Infinity;
    let lastOnset = -Infinity;
    let lastEstimate = -Infinity;
    let estimates = [];
    let current = null;

    function commit(value) {
      envelope[head] = value;
      head = (head + 1) % history;
      filled = Math.min(history, filled + 1);
    }

    function reset() {
      envelope.fill(0);
      recent.length = 0;
      filled = head = 0;
      slot = -1;
      slotValue = 0;
      lastTime = lastOnset = lastEstimate = -Infinity;
      estimates = [];
      current = null;
    }

    function ordered() {
      const out = new Float64Array(filled);
      const start = (head - filled + history) % history;
      for (let i = 0; i < filled; i++) out[i] = envelope[(start + i) % history];
      return out;
    }

    function push(strength, time) {
      const value = Number.isFinite(strength) ? Math.max(0, strength) : 0;
      // A paused clock or a long stall breaks the grid: start over.
      if (time < lastTime || time - lastTime > 1) reset();
      lastTime = time;
      const index = Math.floor(time * rate);
      if (slot < 0) {
        slot = index;
        slotValue = value;
      } else if (index === slot) {
        slotValue = Math.max(slotValue, value);
      } else {
        commit(slotValue);
        for (let missing = slot + 1; missing < index; missing++) commit(0);
        slot = index;
        slotValue = value;
      }

      recent.push(value);
      if (recent.length > 90) recent.shift();
      let mean = 0;
      for (const item of recent) mean += item;
      mean /= recent.length;
      let spread = 0;
      for (const item of recent) spread += (item - mean) ** 2;
      spread = Math.sqrt(spread / recent.length);
      const threshold = Math.max(options.floor ?? .05, mean + 2 * spread, mean * 2.2);
      const onset = recent.length > 10 && value > threshold && time - lastOnset >= minGap;
      if (onset) lastOnset = time;
      return onset;
    }

    // Returns { bpm, confidence } once steady, otherwise null.
    function tempo(time = lastTime) {
      if (time - lastEstimate < .5) return current;
      lastEstimate = time;
      const estimate = filled >= rate * 4 ? estimateTempo(ordered(), rate, options) : null;
      estimates.push(estimate);
      if (estimates.length > 5) estimates.shift();
      const found = estimates.filter(Boolean).map(item => item.bpm).sort((x, y) => x - y);
      // Need agreement across most recent readings before showing a number.
      if (found.length < 3) {
        current = null;
        return current;
      }
      const median = found[Math.floor(found.length / 2)];
      const agreeing = found.filter(bpm => Math.abs(bpm - median) <= median * .04);
      current = agreeing.length >= 3
        ? { bpm: Math.round(median), confidence: estimate?.confidence ?? 0 }
        : null;
      return current;
    }

    return { push, tempo, reset, get lastOnset() { return lastOnset; } };
  }

  const api = { estimateTempo, analyzeBuffer, lowBandFlux, createBeatTracker, MIN_CONFIDENCE };
  // A bundler can wrap this file as a module, so the page's own name for it is always set as well.
  if (typeof module === 'object' && module.exports) module.exports = api;
  root.WavelineBeat = api;
})(typeof globalThis === 'object' ? globalThis : this);
