# Waveline

[Waveline V2](https://saake.dev/lab/waveline/) — Play a local track or the built-in demo, mark a moment, and turn the sound around it into a 1200 × 1200 PNG record sleeve. Choose a contour, halftone, or mosaic treatment, pick an ink palette, and add a title. Audio is processed in your browser without uploads. Browse the [V2 source](./v2/).

## V2 quickstart

From the repository root, start the local server and open [http://localhost:8000/](http://localhost:8000/).

```sh
python -m http.server 8000 --directory v2
```

Run the regression tests with Node.js 18 or newer and installed Google Chrome. Set `CHROME_PATH` to a Chrome or Chromium executable to use a different browser binary.

```sh
npm ci --prefix v2/tests
npm test --prefix v2/tests
```

## V1 project context

Play a track, share its browser tab with audio and watch the frequencies move across a canvas. There’s a simulated signal for trying the patterns in silence.

## What it does

- Open `/live` to connect Spotify, see the current track and album art, pause or
  resume playback, skip tracks, and change the volume.
- Share a browser tab with audio to drive the visualizer. The player also tries
  microphone input. When capture is unavailable, it generates frequency data
  and labels the visualization as simulated.
- Switch between generative particles, a kaleidoscope, plasma, and other Canvas
  modes. The audio panel shows bass, midrange, treble, and volume.
- The optional Gemini request uses the track title, artist, and album to suggest
  a palette, mood, and tempo. Those are estimates. If the request fails, the
  track-info route returns preset values.

## Stack

Next.js 15 App Router, React 19, TypeScript, and Tailwind CSS. Playback uses
Spotify's Web Playback SDK and Web API. The browser's Web Audio API supplies
frequency data for the Canvas renderer.

## Run it locally

1. Use Node.js 20 or later and npm. Create a Spotify developer app and register
   `http://127.0.0.1:3000/callback` as its redirect URI.
2. Set `SPOTIFY_CLIENT_ID` and `SPOTIFY_CLIENT_SECRET` for the server. Set
   `NEXTAUTH_SECRET` to sign the session cookie. Optionally set `GEMINI_API_KEY`
   for track descriptions and visual settings.
3. From the repository root, run

   ```sh
   npm ci
   npm run dev
   ```

4. Open `http://127.0.0.1:3000/live`. Use the registered host and port because
   the callback URL is built from the browser's current origin. In-browser
   Spotify playback requires a Premium account.

## Status

Last worked on in July 2025. The landing page links to `/upload`, but this version has no upload route. The production build skips
TypeScript and lint errors. Spotify sign-in, playback, and Gemini availability
have not been verified against the hosted services. [Hosted player](https://waveline.vercel.app/live).
