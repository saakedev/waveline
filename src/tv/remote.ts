// Handles TV remotes, media keys, coloured TV keys, and game controllers.
// Never steals keys from focused form inputs or open dialogs, and only polls gamepads while one is connected.

export type RemoteAction =
  | 'sceneNext'
  | 'scenePrev'
  | 'lookNext'
  | 'lookPrev'
  | 'playPause'
  | 'next'
  | 'previous'
  | 'volumeUp'
  | 'volumeDown'
  | 'hold'
  | 'leave';

export type RemoteActions = Partial<Record<RemoteAction, () => void>>;

export interface KeyEventLike {
  key?: string;
  keyCode?: number;
  repeat?: boolean;
  defaultPrevented?: boolean;
  ctrlKey?: boolean;
  metaKey?: boolean;
  altKey?: boolean;
  isComposing?: boolean;
  target?: EventTarget | ElementLike | null;
  preventDefault?(): void;
}

export interface ElementLike {
  tagName?: string;
  type?: string;
  isContentEditable?: boolean;
  getAttribute?(name: string): string | null;
  matches?(selector: string): boolean;
  closest?(selector: string): ElementLike | null;
}

export interface RemoteDocumentLike {
  querySelector?(selector: string): unknown;
  addEventListener(type: string, listener: (event: any) => void): void;
  removeEventListener(type: string, listener: (event: any) => void): void;
}

export interface GamepadLike {
  index: number;
  connected?: boolean;
  buttons: ReadonlyArray<{ pressed: boolean; value?: number }>;
  axes: ReadonlyArray<number>;
}

export interface RemoteWindowLike {
  addEventListener(type: string, listener: (event: any) => void): void;
  removeEventListener(type: string, listener: (event: any) => void): void;
  requestAnimationFrame?(cb: (time: number) => void): number;
  cancelAnimationFrame?(id: number): void;
  setInterval?(cb: () => void, ms: number): unknown;
  clearInterval?(id: any): void;
}

export interface RemoteOptions {
  document?: RemoteDocumentLike | null;
  window?: RemoteWindowLike | null;
  getGamepads?: (() => ReadonlyArray<GamepadLike | null>) | null;
  now?: () => number;
  volumeRepeatMs?: number;
}

const KEY_MAP: Record<string, RemoteAction> = {
  ArrowRight: 'sceneNext',
  ArrowLeft: 'scenePrev',
  ArrowUp: 'lookNext',
  ArrowDown: 'lookPrev',
  Enter: 'playPause',
  Escape: 'leave',
  BrowserBack: 'leave',
  GoBack: 'leave',
  XF86Back: 'leave',
  Back: 'leave',
  MediaPlayPause: 'playPause',
  MediaPlay: 'playPause',
  MediaPause: 'playPause',
  MediaTrackNext: 'next',
  MediaFastForward: 'next',
  MediaTrackPrevious: 'previous',
  MediaRewind: 'previous',
  AudioVolumeUp: 'volumeUp',
  VolumeUp: 'volumeUp',
  AudioVolumeDown: 'volumeDown',
  VolumeDown: 'volumeDown',
  ColorF0Red: 'hold',
  Red: 'hold',
  ColorF1Green: 'lookNext',
  Green: 'lookNext',
  ColorF2Yellow: 'lookPrev',
  Yellow: 'lookPrev',
  ColorF3Blue: 'sceneNext',
  Blue: 'sceneNext',
};

// Fallback keyCodes used by older Samsung Tizen, LG webOS, and HbbTV remote browsers.
const LEGACY_KEY_CODES: Record<number, RemoteAction> = {
  403: 'hold',
  404: 'lookNext',
  405: 'lookPrev',
  406: 'sceneNext',
  412: 'previous',
  415: 'playPause',
  19: 'playPause',
  10252: 'playPause',
  417: 'next',
  447: 'volumeUp',
  448: 'volumeDown',
  461: 'leave',
  10009: 'leave',
};

const REPEATABLE: ReadonlySet<RemoteAction> = new Set(['volumeUp', 'volumeDown']);

const GAMEPAD_BUTTONS: ReadonlyArray<readonly [number, RemoteAction]> = [
  [14, 'scenePrev'],
  [15, 'sceneNext'],
  [12, 'lookNext'],
  [13, 'lookPrev'],
  [0, 'playPause'],
  [1, 'leave'],
  [2, 'hold'],
  [3, 'lookNext'],
  [4, 'previous'],
  [5, 'next'],
  [6, 'volumeDown'],
  [7, 'volumeUp'],
  [8, 'leave'],
  [9, 'playPause'],
];

const STICK_PRESS = 0.65;
const STICK_RELEASE = 0.35;
const DEFAULT_VOLUME_REPEAT_MS = 220;

export function mapRemoteKey(key?: string, keyCode?: number): RemoteAction | null {
  if (key && Object.prototype.hasOwnProperty.call(KEY_MAP, key)) return KEY_MAP[key];
  if ((!key || key === 'Unidentified') && keyCode !== undefined && Object.prototype.hasOwnProperty.call(LEGACY_KEY_CODES, keyCode)) {
    return LEGACY_KEY_CODES[keyCode];
  }
  return null;
}

export function isDialogOpen(doc?: RemoteDocumentLike | null): boolean {
  return Boolean(doc?.querySelector?.('dialog[open], [role="dialog"][aria-modal="true"]'));
}

export function isBlockedTarget(target: ElementLike | null | undefined, action: RemoteAction, doc?: RemoteDocumentLike | null): boolean {
  if (isDialogOpen(doc)) return true;
  if (!target) return false;
  if (target.closest?.('dialog[open], [role="dialog"][aria-modal="true"]')) return true;
  if (target.isContentEditable) return true;
  const contentEditable = target.getAttribute?.('contenteditable');
  if (contentEditable === '' || contentEditable === 'true') return true;
  const tag = target.tagName?.toUpperCase();
  if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return true;
  if (target.matches?.('input, textarea, select, [contenteditable="true"], [contenteditable=""]')) return true;
  // Let Enter keep activating focused buttons and links.
  if (action === 'playPause' && (tag === 'BUTTON' || tag === 'A' || tag === 'SUMMARY' || target.matches?.('button, a[href], summary'))) {
    return true;
  }
  return false;
}

interface PadState {
  buttons: Map<number, boolean>;
  repeatAt: Map<number, number>;
  stickX: -1 | 0 | 1;
  stickY: -1 | 0 | 1;
}

export function createGamepadTracker(volumeRepeatMs = DEFAULT_VOLUME_REPEAT_MS) {
  const states = new Map<number, PadState>();

  function getState(index: number): PadState {
    let state = states.get(index);
    if (!state) {
      state = { buttons: new Map(), repeatAt: new Map(), stickX: 0, stickY: 0 };
      states.set(index, state);
    }
    return state;
  }

  return {
    poll(pad: GamepadLike, nowMs: number): RemoteAction[] {
      const state = getState(pad.index);
      const fired: RemoteAction[] = [];

      for (const [buttonIndex, action] of GAMEPAD_BUTTONS) {
        const entry = pad.buttons[buttonIndex];
        const pressed = Boolean(entry?.pressed || (entry?.value ?? 0) > 0.5);
        const was = state.buttons.get(buttonIndex) ?? false;
        state.buttons.set(buttonIndex, pressed);

        if (pressed && !was) {
          fired.push(action);
          if (REPEATABLE.has(action)) state.repeatAt.set(buttonIndex, nowMs + volumeRepeatMs);
        } else if (pressed && was && REPEATABLE.has(action)) {
          const due = state.repeatAt.get(buttonIndex) ?? Infinity;
          if (nowMs >= due) {
            fired.push(action);
            state.repeatAt.set(buttonIndex, nowMs + volumeRepeatMs);
          }
        } else if (!pressed) {
          state.repeatAt.delete(buttonIndex);
        }
      }

      const x = pad.axes[0] ?? 0;
      const y = pad.axes[1] ?? 0;
      const nextX: -1 | 0 | 1 = x >= STICK_PRESS ? 1 : x <= -STICK_PRESS ? -1 : Math.abs(x) <= STICK_RELEASE ? 0 : state.stickX;
      const nextY: -1 | 0 | 1 = y >= STICK_PRESS ? 1 : y <= -STICK_PRESS ? -1 : Math.abs(y) <= STICK_RELEASE ? 0 : state.stickY;
      if (nextX !== state.stickX) {
        if (nextX === 1) fired.push('sceneNext');
        if (nextX === -1) fired.push('scenePrev');
        state.stickX = nextX;
      }
      if (nextY !== state.stickY) {
        if (nextY === -1) fired.push('lookNext');
        if (nextY === 1) fired.push('lookPrev');
        state.stickY = nextY;
      }

      return fired;
    },
    forget(index: number) {
      states.delete(index);
    },
    clear() {
      states.clear();
    },
  };
}

export function listenRemote(actions: RemoteActions, options: RemoteOptions = {}): () => void {
  const doc = options.document !== undefined
    ? options.document
    : (typeof document !== 'undefined' ? document : null);
  const win = options.window !== undefined
    ? options.window
    : (typeof window !== 'undefined' ? window : null);
  const getGamepads = options.getGamepads !== undefined
    ? options.getGamepads
    : (typeof navigator !== 'undefined' && typeof navigator.getGamepads === 'function'
      ? () => navigator.getGamepads()
      : null);
  const now = options.now ?? (() => performance.now());
  const tracker = createGamepadTracker(options.volumeRepeatMs);

  let disposed = false;
  let rafId: number | null = null;
  let intervalId: unknown = null;

  const onKeyDown = (event: KeyEventLike) => {
    if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey || event.isComposing) return;
    const action = mapRemoteKey(event.key, event.keyCode);
    if (!action) return;
    if (event.repeat && !REPEATABLE.has(action)) return;
    const handler = actions[action];
    if (!handler) return;
    if (isBlockedTarget(event.target as ElementLike | null | undefined, action, doc)) return;
    event.preventDefault?.();
    handler();
  };

  const stopPolling = () => {
    if (rafId !== null) {
      win?.cancelAnimationFrame?.(rafId);
      rafId = null;
    }
    if (intervalId !== null) {
      win?.clearInterval?.(intervalId as number);
      intervalId = null;
    }
  };

  const hasConnectedGamepad = () => {
    if (!getGamepads) return false;
    const list = getGamepads() ?? [];
    return list.some(pad => Boolean(pad && pad.connected !== false));
  };

  const pollOnce = () => {
    if (disposed || !getGamepads) { stopPolling(); return false; }
    const pads = getGamepads() ?? [];
    let live = 0;
    const blocked = isDialogOpen(doc);
    const ts = now();
    for (const pad of pads) {
      if (!pad || pad.connected === false) continue;
      live++;
      const fired = tracker.poll(pad, ts);
      if (blocked) continue;
      for (const action of fired) actions[action]?.();
    }
    if (!live) {
      stopPolling();
      return false;
    }
    return true;
  };

  const startPolling = () => {
    if (disposed || !getGamepads || rafId !== null || intervalId !== null) return;
    if (win?.requestAnimationFrame) {
      const tick = () => {
        rafId = null;
        if (!pollOnce() || disposed) return;
        rafId = win.requestAnimationFrame!(tick);
      };
      rafId = win.requestAnimationFrame(tick);
    } else if (win?.setInterval) {
      intervalId = win.setInterval(() => { pollOnce(); }, 16);
    }
  };

  const onConnect = () => { startPolling(); };
  const onDisconnect = (event: { gamepad?: { index?: number } }) => {
    if (typeof event?.gamepad?.index === 'number') tracker.forget(event.gamepad.index);
    if (!hasConnectedGamepad()) stopPolling();
  };

  doc?.addEventListener('keydown', onKeyDown);
  win?.addEventListener('gamepadconnected', onConnect);
  win?.addEventListener('gamepaddisconnected', onDisconnect);
  if (hasConnectedGamepad()) startPolling();

  return () => {
    if (disposed) return;
    disposed = true;
    stopPolling();
    tracker.clear();
    doc?.removeEventListener('keydown', onKeyDown);
    win?.removeEventListener('gamepadconnected', onConnect);
    win?.removeEventListener('gamepaddisconnected', onDisconnect);
  };
}
