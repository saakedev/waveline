// Opens a clean black same-origin window for a TV or second monitor, showing the stage
// canvas as a muted full-window <video> fed by canvas.captureStream().
//
// Background throttling note:
// When a browser window is fully covered (e.g. a fullscreen popup placed over the main tab
// on the same monitor), Chromium marks the main page occluded (`document.hidden === true`),
// pauses `requestAnimationFrame`, and throttles timers. To keep the second screen smooth:
//   1. When Window Management API (`getScreenDetails`) is allowed, we open the popup
//      straight on the other monitor so the main window stays uncovered.
//   2. Active Web Audio playback helps exempt the page from intensive background timer throttling.
//   3. Callers can pass `backgroundTick(dt)` and/or `onOccluded(hidden)`: while the main page
//      is occluded, a Blob Web Worker timer keeps ticking `backgroundTick` so the canvas can
//      keep feeding `captureStream()` even while `requestAnimationFrame` is paused.

export const TITLE_DURATION_MS = 7000;
export const TITLE_FADE_MS = 700;
export const DEFAULT_CAPTURE_FPS = 60;

export interface TitleOverlay {
  title: string;
  artist?: string;
}

export interface ScreenRect {
  left: number;
  top: number;
  width: number;
  height: number;
  isPrimary?: boolean;
  label?: string;
}

export interface ScreenDetailsLike {
  currentScreen?: ScreenRect;
  screens: ScreenRect[];
}

export type SecondScreenError = 'popup-blocked' | 'no-capture' | 'failed';

export interface SecondScreen {
  readonly open: boolean;
  readonly window: Window | null;
  readonly screen: 'secondary' | 'default';
  setTitle(next: TitleOverlay | null): void;
  toggleFullscreen(): Promise<boolean>;
  close(): void;
}

export type SecondScreenResult =
  | { ok: true; screen: SecondScreen }
  | { ok: false; reason: SecondScreenError; message: string };

export interface SecondScreenOptions {
  name?: string;
  frameRate?: number;
  title?: TitleOverlay | null;
  autoFullscreen?: boolean;
  onClose?(): void;
  onOccluded?(hidden: boolean): void;
  backgroundTick?(dt: number): void;
  backgroundFps?: number;
}

// Pure helper: picks another monitor from getScreenDetails() output, if one exists.
export function pickSecondaryScreen(details: ScreenDetailsLike | null | undefined): ScreenRect | null {
  if (!details?.screens?.length || details.screens.length < 2) return null;
  const current = details.currentScreen;
  const others = details.screens.filter(screen => {
    if (!current) return true;
    if (screen === current) return false;
    return screen.left !== current.left
      || screen.top !== current.top
      || screen.width !== current.width
      || screen.height !== current.height;
  });
  if (!others.length) return null;
  // Prefer a non-primary screen (usually the TV / external display).
  return others.find(screen => screen.isPrimary === false) ?? others[0];
}

// Pure helper: builds window.open() features placing the popup cleanly on the chosen screen.
export function buildWindowFeatures(rect: ScreenRect | null): string {
  const parts = ['popup=yes', 'menubar=no', 'toolbar=no', 'location=no', 'status=no', 'scrollbars=no', 'resizable=yes'];
  if (rect) {
    parts.push(
      `left=${Math.round(rect.left)}`,
      `top=${Math.round(rect.top)}`,
      `width=${Math.max(320, Math.round(rect.width))}`,
      `height=${Math.max(240, Math.round(rect.height))}`,
    );
  } else {
    parts.push('width=1280', 'height=720');
  }
  return parts.join(',');
}

// Pure helper: normalizes title overlay text before assigning via textContent.
export function formatOverlayTitle(next: TitleOverlay | null): { title: string; artist: string } | null {
  if (!next) return null;
  const title = next.title.trim();
  const artist = (next.artist ?? '').trim();
  if (!title && !artist) return null;
  return { title, artist };
}

export function buildSecondScreenHtml(): string {
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Waveline TV</title>
<style>
  html, body {
    margin: 0;
    padding: 0;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: #000;
    color: #fff;
    font-family: "Mona Sans", system-ui, -apple-system, sans-serif;
    user-select: none;
    -webkit-user-select: none;
  }
  video {
    position: fixed;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: contain;
    background: #000;
    display: block;
  }
  .wl-title {
    position: fixed;
    left: 0;
    right: 0;
    bottom: 0;
    padding: clamp(2rem, 6vh, 5rem) clamp(2rem, 5vw, 5.5rem);
    background: linear-gradient(to top, rgba(0, 0, 0, 0.72), rgba(0, 0, 0, 0));
    pointer-events: none;
    opacity: 0;
    transform: translateY(14px);
    transition: opacity ${TITLE_FADE_MS}ms ease, transform ${TITLE_FADE_MS}ms ease;
    will-change: opacity, transform;
  }
  .wl-title[data-visible="true"] {
    opacity: 1;
    transform: translateY(0);
  }
  .wl-title h1 {
    margin: 0;
    font-size: clamp(2rem, 5vw, 5.5rem);
    font-weight: 600;
    line-height: 1.04;
    letter-spacing: -0.025em;
    text-shadow: 0 2px 24px rgba(0, 0, 0, 0.75);
  }
  .wl-title p {
    margin: 0.45em 0 0;
    font-size: clamp(1rem, 2.2vw, 2.2rem);
    font-weight: 400;
    line-height: 1.2;
    color: rgba(255, 255, 255, 0.8);
    text-shadow: 0 2px 18px rgba(0, 0, 0, 0.75);
  }
  .wl-title p:empty { display: none; }
</style>
</head>
<body>
  <video id="wl-video" autoplay muted playsinline></video>
  <div id="wl-title" class="wl-title" aria-hidden="true">
    <h1 id="wl-title-name"></h1>
    <p id="wl-title-artist"></p>
  </div>
</body>
</html>`;
}

// Drives a callback from a Worker timer so background tab throttling hurts less while occluded.
function createBackgroundTicker(onTick: (dt: number) => void, fps: number): () => void {
  const intervalMs = Math.max(16, Math.round(1000 / Math.max(1, fps)));
  let last = performance.now();
  const fire = () => {
    const now = performance.now();
    const dt = Math.min(0.1, Math.max(0.001, (now - last) / 1000));
    last = now;
    onTick(dt);
  };

  if (typeof Worker !== 'undefined' && typeof Blob !== 'undefined' && typeof URL?.createObjectURL === 'function') {
    let url = '';
    try {
      const source = `const id = setInterval(() => postMessage(0), ${intervalMs}); self.onmessage = () => clearInterval(id);`;
      url = URL.createObjectURL(new Blob([source], { type: 'text/javascript' }));
      const worker = new Worker(url);
      worker.onmessage = fire;
      return () => {
        worker.postMessage(1);
        worker.terminate();
        URL.revokeObjectURL(url);
      };
    } catch {
      if (url) URL.revokeObjectURL(url);
    }
  }

  const timer = window.setInterval(fire, intervalMs);
  return () => clearInterval(timer);
}

async function querySecondaryScreen(): Promise<ScreenRect | null> {
  const getDetails = (window as unknown as { getScreenDetails?: () => Promise<ScreenDetailsLike> }).getScreenDetails;
  if (typeof getDetails !== 'function') return null;
  try {
    const details = await getDetails.call(window);
    return pickSecondaryScreen(details);
  } catch {
    // Permission denied or unavailable; open a normal window for the user to drag over.
    return null;
  }
}

export async function openSecondScreen(
  canvas: HTMLCanvasElement,
  options: SecondScreenOptions = {},
): Promise<SecondScreenResult> {
  if (typeof canvas.captureStream !== 'function') {
    return { ok: false, reason: 'no-capture', message: 'This browser cannot send the stage picture to another window.' };
  }

  const targetRect = await querySecondaryScreen();
  const popup = window.open('', options.name ?? 'waveline-tv', buildWindowFeatures(targetRect));
  if (!popup || popup.closed) {
    return { ok: false, reason: 'popup-blocked', message: 'Pop-ups are blocked. Allow pop-ups for Waveline to open the TV window.' };
  }

  try {
    // Writing directly to about:blank keeps the window strictly same-origin with no CSP/blob issues.
    popup.document.open();
    popup.document.write(buildSecondScreenHtml());
    popup.document.close();
  } catch {
    try { popup.close(); } catch { /* ignore */ }
    return { ok: false, reason: 'failed', message: 'Could not prepare the TV window.' };
  }

  const video = popup.document.getElementById('wl-video') as HTMLVideoElement | null;
  const titleBox = popup.document.getElementById('wl-title') as HTMLElement | null;
  const titleName = popup.document.getElementById('wl-title-name') as HTMLElement | null;
  const titleArtist = popup.document.getElementById('wl-title-artist') as HTMLElement | null;
  if (!video) {
    try { popup.close(); } catch { /* ignore */ }
    return { ok: false, reason: 'failed', message: 'Could not create the TV video surface.' };
  }

  // Keep the popup strictly silent and autoplay-friendly.
  video.muted = true;
  video.defaultMuted = true;
  video.playsInline = true;
  video.autoplay = true;

  const frameRate = options.frameRate ?? DEFAULT_CAPTURE_FPS;
  let stream: MediaStream | null = null;
  let closed = false;
  let titleTimer = 0;
  let stopBackground: (() => void) | null = null;
  let lastSize = `${canvas.width}x${canvas.height}`;

  const stopStream = () => {
    if (!stream) return;
    for (const track of stream.getTracks()) {
      track.removeEventListener('ended', onTrackEnded);
      track.stop();
    }
    stream = null;
  };

  const attachStream = () => {
    if (closed || popup.closed) return;
    stopStream();
    try {
      const next = canvas.captureStream(frameRate);
      stream = next;
      for (const track of next.getTracks()) track.addEventListener('ended', onTrackEnded);
      video.srcObject = next;
      void video.play().catch(() => {});
    } catch {
      // If capture momentarily fails during context loss, restore/resize will retry.
    }
  };

  const onTrackEnded = () => {
    if (!closed && !popup.closed) attachStream();
  };

  const onContextRestored = () => {
    if (!closed && !popup.closed) attachStream();
  };

  const sizeWatch = typeof ResizeObserver !== 'undefined'
    ? new ResizeObserver(() => {
      if (closed || popup.closed) return;
      const nowSize = `${canvas.width}x${canvas.height}`;
      if (nowSize !== lastSize) {
        lastSize = nowSize;
        if (!stream || stream.getVideoTracks().some(track => track.readyState !== 'live')) attachStream();
        else if (video.paused) void video.play().catch(() => {});
      }
    })
    : null;

  const toggleFullscreen = async (): Promise<boolean> => {
    if (closed || popup.closed) return false;
    try {
      if (popup.document.fullscreenElement) {
        await popup.document.exitFullscreen();
        return false;
      }
      const root = popup.document.documentElement;
      const fsOptions: FullscreenOptions & { screen?: ScreenRect } = { navigationUI: 'hide' };
      if (targetRect) fsOptions.screen = targetRect;
      await root.requestFullscreen(fsOptions);
      return true;
    } catch {
      return false;
    }
  };

  const onPopupDblClick = () => { void toggleFullscreen(); };
  const onPopupKeyDown = (event: KeyboardEvent) => {
    if (event.ctrlKey || event.metaKey || event.altKey || event.repeat) return;
    if (event.key === 'f' || event.key === 'F') {
      event.preventDefault();
      void toggleFullscreen();
    }
  };

  const setTitle = (next: TitleOverlay | null) => {
    if (closed || popup.closed || !titleBox || !titleName || !titleArtist) return;
    window.clearTimeout(titleTimer);
    titleTimer = 0;
    const formatted = formatOverlayTitle(next);
    if (!formatted) {
      titleBox.removeAttribute('data-visible');
      return;
    }
    titleName.textContent = formatted.title;
    titleArtist.textContent = formatted.artist;
    // Reading layout once guarantees the transition runs when swapping titles rapidly.
    void titleBox.offsetWidth;
    titleBox.setAttribute('data-visible', 'true');
    titleTimer = window.setTimeout(() => {
      if (!closed && !popup.closed) titleBox.removeAttribute('data-visible');
    }, TITLE_DURATION_MS);
  };

  const syncVisibility = () => {
    const hidden = document.hidden;
    options.onOccluded?.(hidden);
    if (hidden && options.backgroundTick && !stopBackground) {
      stopBackground = createBackgroundTicker(options.backgroundTick, options.backgroundFps ?? 30);
    } else if (!hidden && stopBackground) {
      stopBackground();
      stopBackground = null;
    }
  };

  const close = () => {
    if (closed) return;
    closed = true;
    window.clearTimeout(titleTimer);
    stopBackground?.();
    stopBackground = null;
    sizeWatch?.disconnect();
    canvas.removeEventListener('webglcontextrestored', onContextRestored);
    document.removeEventListener('visibilitychange', syncVisibility);
    window.removeEventListener('pagehide', close);
    window.removeEventListener('beforeunload', close);
    popup.removeEventListener('pagehide', close);
    popup.document.removeEventListener('dblclick', onPopupDblClick);
    popup.document.removeEventListener('keydown', onPopupKeyDown);
    stopStream();
    try { video.srcObject = null; } catch { /* ignore */ }
    if (!popup.closed) {
      try { popup.close(); } catch { /* ignore */ }
    }
    options.onClose?.();
  };

  popup.document.addEventListener('dblclick', onPopupDblClick);
  popup.document.addEventListener('keydown', onPopupKeyDown);
  popup.addEventListener('pagehide', close);
  canvas.addEventListener('webglcontextrestored', onContextRestored);
  sizeWatch?.observe(canvas);
  document.addEventListener('visibilitychange', syncVisibility);
  window.addEventListener('pagehide', close);
  window.addEventListener('beforeunload', close);

  attachStream();
  syncVisibility();
  if (options.title) setTitle(options.title);
  if (targetRect && options.autoFullscreen !== false) void toggleFullscreen();

  const screen: SecondScreen = {
    get open() { return !closed && !popup.closed; },
    get window() { return closed || popup.closed ? null : popup; },
    screen: targetRect ? 'secondary' : 'default',
    setTitle,
    toggleFullscreen,
    close,
  };
  return { ok: true, screen };
}
