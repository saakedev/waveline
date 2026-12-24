# Hosting the page

`cargo run -p page` makes `dist/`: static files with no server, keys or accounts behind them. Every address inside is relative, so it runs at any address and in any folder.

- **It needs HTTPS.** Sharing a tab, the microphone and saved songs only work on a secure page.
- **The address must end in a slash** (`/waveline/`). Redirect `/waveline` to it.
- **`Permissions-Policy`**, if you send one, must allow `display-capture`, `microphone` and `fullscreen` for the page. In a frame, add `allow="display-capture; microphone; fullscreen; autoplay"`.
- **`.wasm` files** must be sent as `application/wasm`, and are worth compressing: that makes them a third of the size.
- **`Content-Security-Policy`**, if you send one, must allow `'wasm-unsafe-eval'` for scripts and `blob:` for media and workers. Styles are set inline. The Spotify login also needs `https://sdk.scdn.co`, `https://*.spotify.com` and `https://*.scdn.co`.
- **No `Cross-Origin-Embedder-Policy`**: Spotify’s player does not load under it.
- **Caching:** files in `assets/` carry a hash and can be kept for good. `index.html` should not be.

## Your own demo song

"Play a demo" plays music Waveline makes itself. To greet people with a song you may use, name it while you build: `WAVELINE_SONG=song.mp3 cargo run -p page`. Its title and cover come from its tags.

## Your own Spotify login

The login works without a server and without a client secret.

1. Create an app at [developer.spotify.com](https://developer.spotify.com/dashboard) with the Web API and the Web Playback SDK, and add your page’s exact address as a redirect URI.
2. Put its Client ID and your address in `app/src/web/spotify.rs`.

New Spotify apps only work for their owner and a few people the owner adds. Read Spotify’s developer terms before you open yours to others; they limit what may be shown together with its music.
