# Waveline

[Waveline V2](./v2/) has six live visualizers for the built-in demo, local audio, and microphone input. Play Along mixes microphone input into the visuals while you listen. Local audio is processed in your browser. Mark a moment from the demo or a local track and turn it into a 1200 × 1200 PNG record sleeve with a contour, halftone, or mosaic treatment, your choice of ink palette, and a title.

Paste a Spotify track, album or playlist to open its official player. Starting local audio silences the player. Choose **Switch to Spotify** to return to the same selection. For control of a signed-in Spotify device, expand the account setup panel and register the callback shown there with your Spotify app. Account control needs Premium and an active device. The live visuals and cover export use local audio sources.

[Hosted Lab edition](https://saake.dev/lab/waveline/)

## V2 quickstart

From the repository root, start the local server and open [http://localhost:8000/](http://localhost:8000/).

```sh
python -m http.server 8000 --directory v2
```

Run the regression tests from a Git checkout with full history, Node.js 18 or newer, and installed Google Chrome. Set `CHROME_PATH` to a Chrome or Chromium executable to use a different browser binary.

```sh
cd v2/tests
npm ci
npm test
```

The default suite uses a simulated Spotify service. From the same directory, run `npm run test:spotify-live` for the optional official-embed playback check, which requires internet access.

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
