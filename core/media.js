// Media keys, headphones and the lock screen.
export function connectMediaKeys({ audio, player, library }) {
  const session = navigator.mediaSession;
  if (!session) return;
  const handlers = {
    play: () => player.play(),
    pause: () => player.pause(),
    previoustrack: () => player.previous(),
    nexttrack: () => player.next(),
    seekbackward: ({ seekOffset = 10 }) => audio.seek(audio.position - seekOffset),
    seekforward: ({ seekOffset = 10 }) => audio.seek(audio.position + seekOffset),
    seekto: ({ seekTime }) => audio.seek(seekTime),
  };
  for (const [name, handler] of Object.entries(handlers)) {
    try {
      session.setActionHandler(name, handler);
    } catch {
      // Older browsers know fewer of these.
    }
  }

  function show() {
    const track = library.current;
    session.playbackState = audio.playing ? 'playing' : track ? 'paused' : 'none';
    if (!track) session.metadata = null;
    if (!track || !window.MediaMetadata) return;
    session.metadata = new MediaMetadata({
      title: track.title, artist: track.artist, album: track.album, artwork: track.artwork ? [{ src: track.artwork, sizes: '512x512' }] : [],
    });
    const { duration, position } = audio;
    if (duration > 0) session.setPositionState?.({ duration, position: Math.min(position, duration), playbackRate: 1 });
  }
  audio.on('state', show);
  library.on('current', show);
}
