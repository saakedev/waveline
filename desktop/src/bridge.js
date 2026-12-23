// The only way from the page to the app. The page never sees Tauri itself (src/desk.ts uses just this).
(() => {
  const tauri = () => window.__TAURI__;
  const self = () => tauri().window.getCurrentWindow();
  let tell = () => {};
  const hear = now => tell(now);
  window.wavelineApp = Object.freeze({
    async playing(listener) {
      let told = false;
      tell = listener;
      // First the news, then how things stand: the other way round, a song that starts in between would be missed.
      await tauri().event.listen('playing', ({ payload }) => { told = true; hear(payload); });
      const now = await tauri().core.invoke('now_playing');
      if (!told) hear(now);
    },
    press: (what, seconds) => void tauri().core.invoke('press', { what, seconds: seconds ?? null }),
    // Sound as it is played: pairs of 32-bit numbers, left and right, at the rate that was asked for.
    async listen(rate, take, lost) {
      const channel = new (tauri().core.Channel)();
      channel.onmessage = piece => (piece instanceof ArrayBuffer ? take(new Float32Array(piece)) : ArrayBuffer.isView(piece) || Array.isArray(piece) ? take(new Float32Array(Uint8Array.from(piece).buffer)) : lost(String(piece)));
      const id = await tauri().core.invoke('listen', { rate, channel });
      return () => void tauri().core.invoke('deafen', { id });
    },
    minimize: () => void self().minimize(),
    maximize: () => void self().toggleMaximize(),
    close: () => void self().close(),
  });
})();
