# Hosting the page

`npm run build` makes `dist/`: static files with no server, keys or accounts behind them. Every address inside is relative, so it runs at any address and in any folder.

- **It needs HTTPS.** Sharing a tab, the microphone and saved songs only work on a secure page.
- **The address must end in a slash** (`/waveline/`). Redirect `/waveline` to it.
- **`Permissions-Policy`**, if you send one, must allow `display-capture`, `microphone` and `fullscreen` for the page. In a frame, add `allow="display-capture; microphone; fullscreen; autoplay"`.
- **`Content-Security-Policy`**, if you send one: scripts, fonts and pictures come from the page itself; pictures and media also use `blob:` and `data:`, and styles are set inline.
- **Caching:** files in `assets/` carry a hash and can be kept for good. `index.html` should not be.
- **The app:** set `VITE_APP` to the address of an installer while building, and Windows visitors see “Get the app for Windows”.

## Your own Spotify login

The login works without a server and without a client secret.

1. Create an app at [developer.spotify.com](https://developer.spotify.com/dashboard) with the Web API and the Web Playback SDK, and add your page’s exact address as a redirect URI.
2. Put its Client ID and your address in `src/spotify/id.ts`.

New Spotify apps only work for their owner and a few people the owner adds. Read Spotify’s developer terms before you open yours to others; they limit what may be shown together with its music.
