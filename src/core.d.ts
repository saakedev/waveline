// The sound engine, queue and tag reader are plain JavaScript in core/, with no interface of their own.
// These describe the parts the new interface uses.
type Off = () => void;

declare module '@core/audio.js' {
  export interface Input { kind: 'tab' | 'self' | 'mic' | 'computer'; mode: 'solo' | 'along'; surface: string; volume: boolean; lift(by: number): void }
  export interface Audio {
    on(name: string, handler: (detail: any) => void): Off;
    play(): Promise<boolean>; pause(): void; toggle(): void; seek(seconds: number): void;
    startInput(kind: 'tab' | 'self' | 'mic' | 'computer', mode?: 'solo' | 'along'): Promise<Input | null>; stopInput(tell?: boolean): void;
    setVolume(value: number): void; read(frame: any, now: number): boolean; close(): Promise<void>; open(): AudioContext; unlock(): void;
    listenIn(node: AudioNode): Off;
    readonly playing: boolean; readonly waiting: boolean; readonly active: boolean; readonly position: number; readonly duration: number;
    readonly input: Input | null; readonly pending: { kind: string } | null; readonly tempo: { bpm: number } | null; readonly volume: number;
  }
  export function createAudio(options?: { tabVolume?: boolean; computer?: (context: AudioContext) => Promise<{ node: AudioNode; stop(): void }> }): Audio;
}
declare module '@core/library.js' {
  export interface Track { id: string; kind: 'file' | 'demo'; title: string; artist: string; album: string; duration: number; artwork: string; demo?: string; file?: File }
  export interface Library {
    ready: Promise<unknown>; readonly tracks: readonly Track[]; readonly current: Track | null; readonly hasNext: boolean; readonly upcoming: readonly Track[];
    shuffle: boolean; repeat: 'off' | 'all' | 'one';
    on(name: string, handler: (detail: any) => void): Off;
    addDemo(id: string): Track | null; remove(id: string): Track | null; restore(): void; forget(): void; clear(): Track[];
    move(id: string, to: number): boolean; select(id: string): Track | null; flush(): Promise<void>;
  }
  export function createLibrary(options: any): Library;
  export function openStorage(name?: string): unknown;
  export function filesFromDrop(data: DataTransfer): Promise<File[]>;
}
declare module '@core/player.js' {
  import type { Audio } from '@core/audio.js';
  import type { Library, Track } from '@core/library.js';
  export interface Player {
    on(name: string, handler: (detail: any) => void): Off;
    play(): Promise<void>; pause(): void; toggle(): void; next(): void; previous(): void; revive(): void;
    add(files: File[], options?: { play?: boolean }): Promise<{ added: Track[]; duplicates: unknown[]; skipped: { name: string; reason: string }[] }>;
    readonly loaded: { peaks: { loud: Float32Array; bright: Float32Array } | null; track: Track; partial?: boolean; readonly channels: Float32Array[]; buffer: AudioBuffer } | null;
    readonly loading: { track: Track; play: boolean } | null; readonly tempo: { bpm: number } | null;
  }
  export function createPlayer(parts: { audio: Audio; library: Library }): Player;
}
declare module '@core/demos.js' { export const DEMOS: { id: string; title: string; artist: string; bpm: number; seconds: number }[] }
declare module '@core/media.js' { export function connectMediaKeys(parts: any): void }
declare module '@core/actions.js' {
  export interface Action { id: string; label: string; group: string; keys?: string[]; repeat?: boolean; modal?: boolean; enabled?(): boolean; run(event?: Event): void }
  export function register(...actions: Action[]): void;
  export function listen(target?: Document): void;
  export function listActions(): Action[];
}
declare module '@core/sleeve/artwork.js' { export function inksFromImage(data: ImageData, name?: string): { ground: string; bright: string; accent: string; mid: string; paper: string } }
declare module '@core/visual/ear.js' { export function createEar(): { update(frame: any, dt: number): void; reset(): void } }
declare module '@core/visual/pace.js' { export function createPace(steps: number): { readonly step: number; push(now: number, elapsed: number): boolean } }
declare module '@core/visual/gl.js' {
  export interface Target { fbo: WebGLFramebuffer; texture: WebGLTexture; width: number; height: number; bind(): void; dispose(): void }
  export interface Pair { readonly read: Target; readonly write: Target; swap(): void; dispose(): void }
  export function pair(gl: WebGL2RenderingContext, width: number, height: number, options?: object): Pair;
  export type Setters = Record<string, (value: any, unit?: number) => void>;
  export function program(gl: WebGL2RenderingContext, vert: string | null, frag: string): WebGLProgram;
  export function uniforms(gl: WebGL2RenderingContext, made: WebGLProgram): Setters;
  export function fullscreen(gl: WebGL2RenderingContext): () => void;
  export function target(gl: WebGL2RenderingContext, width: number, height: number, options?: object): Target;
  export function halfFloat(gl: WebGL2RenderingContext): object | null;
}
