# Waveline

Waveline is a browser music visualizer and record-sleeve press. Play the built-in demo, a file from your computer or your microphone, watch six visual modes react to it, then pin a moment and save it as a PNG cover: 1200 × 1200, a 3000 × 3000 streaming master, or a 1080 × 1920 story.

The current app is the static site in [`v2/`](./v2/). The Next.js app at the repository root (`src/`) is the older V1 player, kept for reference (see [Legacy V1](#legacy-v1)).

## What works

- **Live visuals.** Six modes (3D tunnel, kaleidoscope, particles, waveform, spectrum, dither) driven by Web Audio analysis of the demo, a local file or the microphone. Bass, mid and treble levels are shown as you play, and the stage can go full screen.
- **Tempo.** A readout measures the tempo from the audio itself (the whole track for files and the demo, live for the microphone), shows a beat light, says when it is still detecting, and the visuals pulse on the beat.
- **Video clips.** Record up to 15 seconds of the visuals with the sound that drives them (the track, the microphone or both) and download it as a WebM video, or MP4 where the browser only records that. Browsers without canvas capture or `MediaRecorder` say so instead of offering the button.
- **Play Along.** Mixes your microphone into the visuals while a track plays, so you can play or sing over it.
- **Cover studio.** Pin a moment from the demo or a local track, pick a print treatment (contour, halftone or type mosaic) and an ink (cobalt, vermilion or acid), type a title, and save it at 1200 × 1200, 3000 × 3000 (re-drawn at full resolution, the size streaming services ask for) or as a 1080 × 1920 story with the moment and tempo.
- **Spotify, for listening.** Paste a Spotify track, album or playlist link to play it in Spotify's official embed. Starting local audio silences it, and **Switch to Spotify** goes back to the same selection. Spotify audio does not drive the visuals or covers, because browsers do not let a page read another service's audio.
- **Optional Spotify account control.** Previous, play/pause, next and volume for a signed-in device, tucked under **Advanced: remote control** in the Spotify panel so listening never asks for setup. It needs your own Spotify developer app's client ID (unless the page is configured with one through `data-spotify-client-id`), a Premium account and an active device.

Files work if your browser can decode them, typically MP3, WAV, FLAC, OGG/Opus, M4A/AAC and AIFF.

## Privacy

Your audio stays in your browser. Files you open and microphone input are decoded and analysed on the page with the Web Audio API. The v2 app has no server of its own and sends your audio nowhere. Cover PNGs and video clips are made on the page and downloaded straight to your device.

The only network traffic is for Spotify features you choose to use: the embed loads from `open.spotify.com`, and account control talks to `accounts.spotify.com` and `api.spotify.com`. Spotify tokens are held in memory for the open tab; the sign-in handshake briefly uses `sessionStorage`.

## Run it locally

V2 is plain HTML, CSS and JavaScript with no build step. From the repository root:

```sh
python -m http.server 8000 --directory v2
```

Then open <http://127.0.0.1:8000/>. Any static file server works. Browsers only allow the microphone on a local address or HTTPS, and Spotify account control only accepts `127.0.0.1` or HTTPS, not `localhost`.

## Run the tests

The v2 suite drives Google Chrome with Playwright. It needs Node.js 18 or newer, Chrome installed, and a Git checkout with full history, because one test compares cover exports against an earlier commit. Set `CHROME_PATH` to use a different Chrome or Chromium binary.

```sh
cd v2/tests
npm ci
npm test
```

The default run uses a simulated Spotify service. It covers the six modes, upload and seek, microphone denial, Play Along, full screen, cover export compatibility, the mobile layout and a strict `default-src 'self'` Content Security Policy. `npm test` also runs the browser-free unit tests for the beat and tempo detector, which you can run alone with `node --test beat.test.cjs`. `npm run test:spotify-live` adds an optional check against the real Spotify embed and needs internet access.

## Design

The look is a pressing-plant console: one warm dark palette with a single chartreuse signal colour. Cobalt, vermilion and acid are print inks for artwork only. Every colour, size and font is a custom property in the `:root` block of `v2/style.css`.

Type is Big Shoulders Display for the wordmark and headings, IBM Plex Mono for clocks and readouts, and the system sans for everything else. The fonts are self-hosted in `v2/fonts/` under the SIL Open Font License, so the page works under a same-origin CSP. Controls are at least 44 px, and the listener adapts to its own width with container queries.

## Legacy V1

The repository root is a Next.js 15 app from July 2025 that tried to visualize Spotify playback at `/live`. Browsers cannot read Spotify's audio, so it falls back to tab sharing or simulated frequency data. Its optional Gemini call guesses palette and tempo from the track title, not the audio. It is kept for reference; new work happens in `v2/`. It is deployed at <https://waveline.vercel.app/>, which rebuilds from `main`.

To run it, use Node.js 20 or later and create a Spotify developer app with `http://127.0.0.1:3000/callback` as a redirect URI. Copy `.env.example` to `.env.local` and fill in `SPOTIFY_CLIENT_ID`, `SPOTIFY_CLIENT_SECRET` and `NEXTAUTH_SECRET` (`GEMINI_API_KEY` is optional), then run `npm ci` and `npm run dev` and open <http://127.0.0.1:3000/live>. In-browser playback needs Spotify Premium.

## License

See [LICENSE](./LICENSE).
