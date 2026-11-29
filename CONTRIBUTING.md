# Working on Waveline

Follow [the local setup](README.md#run-it-locally) and open the player at `/live`.

- For visual modes, start with [MainVisualizer](src/components/MainVisualizer.tsx) and [GenerativeVisualizer](src/components/GenerativeVisualizer.tsx).
- For playback and frequency data, start with [useSpotifyPlayer](src/hooks/useSpotifyPlayer.ts).
- For track-derived settings, inspect the [track-info handler](src/app/api/track-info/route.ts).

Try a visual change with captured audio and with the simulated input. In a pull request, include the browser and signal source you used. A short recording helps reviewers see timing changes.
