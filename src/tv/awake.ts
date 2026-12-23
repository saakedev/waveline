// Keeps the TV awake and hides the idle mouse pointer.
// Re-asks for Screen Wake Lock whenever the page becomes visible again; harmless where missing.

export const POINTER_IDLE_MS = 2500;

export interface WakeLockSentinelLike {
  released?: boolean;
  release(): Promise<void>;
  addEventListener?(type: string, listener: () => void): void;
  removeEventListener?(type: string, listener: () => void): void;
}

export interface WakeLockLike {
  request(type: 'screen'): Promise<WakeLockSentinelLike>;
}

export interface DocumentLike {
  visibilityState?: string;
  documentElement?: { style: { cursor: string } } | null;
  addEventListener(type: string, listener: () => void, options?: AddEventListenerOptions): void;
  removeEventListener(type: string, listener: () => void): void;
}

export interface WindowLike {
  addEventListener(type: string, listener: () => void, options?: AddEventListenerOptions): void;
  removeEventListener(type: string, listener: () => void): void;
}

export interface AwakeEnv {
  wakeLock?: WakeLockLike | null;
  document?: DocumentLike | null;
  window?: WindowLike | null;
  idleMs?: number;
  setTimeout?: (fn: () => void, ms: number) => unknown;
  clearTimeout?: (handle: unknown) => void;
}

const noop = () => {};

export function keepAwake(on = true, env: AwakeEnv = {}): () => void {
  if (!on) return noop;

  const wakeLock = env.wakeLock !== undefined
    ? env.wakeLock
    : (typeof navigator !== 'undefined' ? (navigator as unknown as { wakeLock?: WakeLockLike }).wakeLock ?? null : null);
  const doc = env.document !== undefined
    ? env.document
    : (typeof document !== 'undefined' ? document : null);
  const win = env.window !== undefined
    ? env.window
    : (typeof window !== 'undefined' ? window : null);
  const idleMs = env.idleMs ?? POINTER_IDLE_MS;
  const startTimer = env.setTimeout ?? ((fn: () => void, ms: number) => setTimeout(fn, ms));
  const stopTimer = env.clearTimeout ?? ((handle: unknown) => clearTimeout(handle as ReturnType<typeof setTimeout>));

  let disposed = false;
  let sentinel: WakeLockSentinelLike | null = null;
  let asking = false;
  let timer: unknown = null;
  let hidden = false;
  let savedCursor = '';

  const onRelease = () => {
    sentinel = null;
  };

  async function requestLock() {
    if (disposed || !wakeLock || typeof wakeLock.request !== 'function' || sentinel || asking) return;
    if (doc && doc.visibilityState && doc.visibilityState !== 'visible') return;
    asking = true;
    try {
      const next = await wakeLock.request('screen');
      if (disposed) {
        await next?.release().catch(() => {});
        return;
      }
      sentinel = next ?? null;
      sentinel?.addEventListener?.('release', onRelease);
    } catch {
      // Blocked by policy, battery saver, or unsupported platform.
    } finally {
      asking = false;
    }
  }

  const onVisibility = () => {
    if (doc?.visibilityState === 'visible') void requestLock();
  };

  function showCursor() {
    if (!hidden) return;
    hidden = false;
    const style = doc?.documentElement?.style;
    if (style && style.cursor === 'none') style.cursor = savedCursor;
  }

  function hideCursor() {
    if (disposed || hidden) return;
    const style = doc?.documentElement?.style;
    if (!style) return;
    savedCursor = style.cursor;
    style.cursor = 'none';
    hidden = true;
  }

  const wakeCursor = () => {
    showCursor();
    if (timer !== null) stopTimer(timer);
    if (!disposed) timer = startTimer(hideCursor, idleMs);
  };

  const events = ['pointermove', 'pointerdown', 'mousemove'] as const;
  if (doc) doc.addEventListener('visibilitychange', onVisibility);
  if (win) {
    for (const name of events) win.addEventListener(name, wakeCursor, { passive: true });
    wakeCursor();
  }
  void requestLock();

  return () => {
    if (disposed) return;
    disposed = true;
    if (timer !== null) {
      stopTimer(timer);
      timer = null;
    }
    showCursor();
    if (doc) doc.removeEventListener('visibilitychange', onVisibility);
    if (win) {
      for (const name of events) win.removeEventListener(name, wakeCursor);
    }
    const active = sentinel;
    sentinel = null;
    if (active) {
      active.removeEventListener?.('release', onRelease);
      void active.release().catch(() => {});
    }
  };
}
