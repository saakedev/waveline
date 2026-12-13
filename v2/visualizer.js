'use strict';

// `pulse` returns 0..1: 1 on a detected beat, decaying until the next one.
function createWavelineVisualizer(canvas, levels, source, pulse = () => 0) {
  const ctx = canvas.getContext('2d', { alpha: false });
  if (!ctx) return { start() {}, stop() {}, setMode() {}, setPaused() {} };
  const motion = matchMedia('(prefers-reduced-motion: reduce)');
  const tau = Math.PI * 2;
  const cyan = '#00f0ff';
  const pink = '#ff0055';
  const lime = '#bfff00';
  const palette = [cyan, pink, lime];
  const particles = Array.from({ length: 220 }, () => ({
    angle: Math.random() * tau,
    radius: Math.random() * .45,
    size: Math.random() * 3 + 1,
    speed: Math.random() * 1.5 + .5,
  }));
  // The original live engine used a 1024-point FFT and these three bin ranges.
  const bins = new Uint8Array(512);
  let pcm = new Float32Array(1024);
  let phase = 0;
  let rotation = 0;
  let tunnelZ = 0;
  let mode = 'audioTunnel';
  let width = 0;
  let height = 0;
  let unit = 1;
  let frame = 0;
  let lastTime = 0;
  let nextMeter = 0;
  let hasSignal = false;
  let audible = false;
  let running = false;
  let paused = false;
  let visible = true;

  function clampUnit(value) {
    return Number.isFinite(value) ? Math.min(1, Math.max(0, value)) : 0;
  }

  function frequency(index, idle = 0) {
    return hasSignal ? bins[index % 256] / 255 : idle;
  }

  function band(start, end) {
    let sum = 0;
    for (let i = start; i < end; i++) sum += bins[i];
    return sum / (end - start) / 255;
  }

  function trace(x, y, index) {
    if (index === 0) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
  }

  function audioTunnel(bass) {
    const fov = 420;
    ctx.translate(width / 2, height / 2);
    for (let r = 0; r < 54; r++) {
      const z = ((r * 24 - tunnelZ % 24 + 1300) % 1300) + 30;
      const scale = fov / (z + 150);
      const freq = frequency(r * 5, (Math.sin(r * .2 + phase) + 1) / 2);
      const radius = (180 + freq * 140 + bass * 150) * scale * unit;
      const twist = rotation + r * .08 * 4.2;
      ctx.beginPath();
      for (let s = 0; s <= 8; s++) {
        const angle = s * tau / 8 + twist;
        trace(Math.cos(angle) * radius, Math.sin(angle) * radius, s);
      }
      ctx.strokeStyle = r % 2 ? pink : cyan;
      ctx.globalAlpha = Math.max(.05, 1 - z / 1300) * (.4 + freq * .6);
      ctx.lineWidth = Math.max(.8, (1.5 + bass * 2.5) * scale * unit);
      ctx.shadowBlur = (12 + bass * 25) * scale * unit;
      ctx.stroke();
    }
    ctx.beginPath();
    ctx.arc(0, 0, (25 + bass * 70) * unit, 0, tau);
    ctx.strokeStyle = ctx.shadowColor = lime;
    ctx.lineWidth = 2 * unit;
    ctx.globalAlpha = .9;
    ctx.shadowBlur = 25 * unit;
    ctx.stroke();
  }

  function kaleidoscope(bass) {
    ctx.translate(width / 2, height / 2);
    ctx.rotate(rotation);
    for (let s = 0; s < 12; s++) {
      ctx.save();
      ctx.rotate(s * tau / 12);
      if (s % 2) ctx.scale(1, -1);
      ctx.beginPath();
      ctx.strokeStyle = palette[s % 3];
      ctx.lineWidth = (1.5 + bass * 3.5) * unit;
      ctx.shadowBlur = (15 + bass * 35) * unit;
      for (let i = 0; i < 40; i++) {
        const freq = frequency(i * 6, (Math.sin(i * .2 + phase) + 1) / 2);
        const r = (i * 10 + freq * 120 + bass * 80) * unit;
        const theta = i * .14 + phase * .6;
        trace(Math.cos(theta) * r, Math.sin(theta) * r, i);
      }
      ctx.stroke();
      ctx.restore();
    }
  }

  function swarm(bass, step) {
    ctx.translate(width / 2, height / 2);
    particles.forEach((particle, i) => {
      const freq = frequency(i * 4, .4);
      particle.angle += (particle.speed * .015 + bass * .04) * (i % 2 ? -1 : 1) * step;
      const orbit = (particle.radius * width + 30 * unit) * (1 + freq * .6 + bass * .4);
      ctx.beginPath();
      ctx.arc(Math.cos(particle.angle) * orbit, Math.sin(particle.angle) * orbit,
        particle.size * (1 + freq * 2 + bass * 2.5) * unit, 0, tau);
      ctx.fillStyle = i % 2 ? pink : cyan;
      ctx.shadowBlur = (12 + bass * 25) * unit;
      ctx.fill();
    });
  }

  function waveform(bass) {
    ctx.beginPath();
    ctx.strokeStyle = cyan;
    ctx.lineWidth = (2.5 + bass * 2) * unit;
    ctx.shadowBlur = (20 + bass * 30) * unit;
    for (let i = 0; i <= 180; i++) {
      const x = i * width / 180;
      const sine = !hasSignal || audible ? Math.sin(i * .06 + phase) * (30 + bass * 100) : 0;
      const freq = hasSignal ? frequency(i * 3) * 70 * (i % 2 ? -1 : 1) : 0;
      const sample = audible ? pcm[Math.floor(i * (pcm.length - 1) / 180)] * height * .32 : 0;
      trace(x, height / 2 + (sine + freq) * unit + sample, i);
    }
    ctx.stroke();
  }

  function spectrum() {
    const spacing = width * .9 / 64;
    for (let i = 0; i < 64; i++) {
      const freq = frequency(i * 4, (Math.sin(i * .2 + phase) + 1) * .35);
      const bar = Math.max(6 * unit, freq * height * .75);
      const x = width * .05 + i * spacing;
      const y = height - bar - 30 * unit;
      const gradient = ctx.createLinearGradient(0, y, 0, y + bar);
      gradient.addColorStop(0, cyan);
      gradient.addColorStop(1, pink);
      ctx.fillStyle = gradient;
      ctx.shadowBlur = (15 + freq * 20) * unit;
      ctx.fillRect(x, y, spacing * .65, bar);
    }
  }

  function ditherPulse(bass) {
    ctx.translate(width / 2, height / 2);
    ctx.setLineDash([4 * unit, 6 * unit]);
    ctx.lineDashOffset = -phase * 9 * unit;
    for (let r = 0; r < 16; r++) {
      const freq = frequency(r * 16, .3);
      const radius = (r * 26 + 25) * unit * (1 + bass * .4 + freq * .3);
      ctx.beginPath();
      ctx.arc(0, 0, radius, 0, tau);
      ctx.strokeStyle = r % 2 ? lime : cyan;
      ctx.lineWidth = (1.5 + freq * 2) * unit;
      ctx.shadowBlur = (15 + freq * 20) * unit;
      ctx.stroke();
    }
  }

  const painters = { audioTunnel, kaleidoscope, particles: swarm, waveform, spectrum, ditherPulse };

  function clear() {
    ctx.fillStyle = '#05070a';
    ctx.fillRect(0, 0, width, height);
  }

  function resize() {
    const bounds = canvas.getBoundingClientRect();
    const dpr = Math.min(devicePixelRatio || 1, 1.5);
    width = bounds.width;
    height = bounds.height;
    unit = Math.max(.36, Math.min(1.55, Math.min(width, height) / 470));
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    clear();
    if (paused) still();
  }

  // Paint one frame. A still frame (paused visuals) reads the audio but does not advance motion.
  function render(now, still = false) {
    const dt = Math.min(40, lastTime ? now - lastTime : 1000 / 60);
    lastTime = now;
    const step = still ? 0 : dt * .06 * (motion.matches ? .5 : 1);
    const analyser = source();
    let bass = 0;
    let mid = 0;
    let treble = 0;
    hasSignal = Boolean(analyser);
    audible = false;
    if (analyser) {
      if (pcm.length !== analyser.fftSize) pcm = new Float32Array(analyser.fftSize);
      analyser.getFloatTimeDomainData(pcm);
      // An active input can be genuinely silent while the FFT still holds its decay.
      audible = pcm.some(value => Math.abs(value) >= .0005);
      if (audible) analyser.getByteFrequencyData(bins);
      else bins.fill(0);
      bass = band(0, 24);
      mid = band(24, 128);
      treble = band(128, 384);
    }
    if (now >= nextMeter) {
      const percent = value => Math.round(value * 100);
      levels.textContent = `Bass ${percent(bass)}% · Mid ${percent(mid)}% · Treble ${percent(treble)}%`;
      nextMeter = now + 120;
    }
    // Detected beats push every mode outward for a moment on top of the bass level.
    const kick = hasSignal && audible ? clampUnit(pulse()) : 0;
    const energy = hasSignal ? Math.min(1, bass + kick * .35) : .05 + Math.sin(phase * .8) * .03;
    phase += (.02 + energy * .08) * step;
    rotation += (.003 + energy * .02) * step;
    tunnelZ += (4 + energy * 18) * step;
    if (still) clear();
    else {
      ctx.fillStyle = `rgba(5, 7, 10, ${1 - .78 ** step})`;
      ctx.fillRect(0, 0, width, height);
    }
    ctx.save();
    ctx.shadowColor = cyan;
    painters[mode](energy, step);
    ctx.restore();
  }

  function draw(now) {
    render(now);
    frame = requestAnimationFrame(draw);
  }

  function still() {
    if (!width || !height) return;
    lastTime = 0;
    render(performance.now(), true);
    lastTime = 0;
  }

  function schedule() {
    if (running && visible && !paused && !frame) frame = requestAnimationFrame(draw);
  }

  function pause() {
    cancelAnimationFrame(frame);
    frame = 0;
    lastTime = 0;
  }

  const size = new ResizeObserver(resize);
  const visibility = new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting;
    if (!running || !visible) pause();
    else schedule();
  });

  return {
    start() {
      if (running) return;
      running = true;
      resize();
      size.observe(canvas);
      visibility.observe(canvas);
    },
    stop() {
      running = false;
      size.disconnect();
      visibility.disconnect();
      pause();
    },
    setMode(next) {
      if (!Object.hasOwn(painters, next)) return;
      mode = next;
      clear();
      if (paused) still();
    },
    // Paused visuals hold a still frame of the current mode and audio.
    setPaused(next) {
      paused = Boolean(next);
      if (paused) {
        // Keep the frame already on screen; a resize or mode change repaints a still one.
        pause();
      } else {
        schedule();
      }
    },
    get paused() { return paused; },
  };
}
