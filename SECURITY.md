# Security and privacy

## Report a security issue

[Open a private security advisory](https://github.com/saakedev/waveline/security/advisories/new). Include the Waveline version, operating system, what you did and what happened. Please leave personal files, account information and private recordings out of the report. Fixes target the latest release.

## Before installing

Get Waveline from [GitHub Releases](https://github.com/saakedev/waveline/releases). The [v1.6 verification notes](docs/VERIFY.md) include file hashes, scan results and signing status for Windows, Mac and Linux.

## Audio, files and permissions

Waveline analyses sound on your device. It does not upload the audio it hears. You choose a local file, an input such as a microphone or audio from an app or browser tab.

- **Windows** uses the device or app you select. It can read the song title and artwork provided by the operating system.
- **Mac** asks for system audio access to hear other apps, and microphone access if you select an input. Playback controls for Spotify or Music may ask for Automation permission.
- **Browser** asks before capturing a tab or microphone. You choose the source again when starting a new capture. Songs added to the browser library can stay in its local database. Clearing site data also removes that library.

Clips are saved locally. Only music files you open can supply sound to exported clips. See [Windows clips](app/src/native/clip.rs) and [browser clips](app/src/web/clip.rs).

## What connects to the internet

| Feature | Connection |
| --- | --- |
| [Windows updates](app/src/native/newer.rs) | By default Waveline checks GitHub Releases twice a day and verifies downloaded updates against the accompanying SHA-256 file. You can disable automatic updates in Settings. |
| [Linux portable updates](app/src/native/linux/update.rs) | Marked portable builds check GitHub Releases on launch and every 12 hours by default. The updater sends no settings, media or account data. It verifies both GitHub asset digests and the archive checksum in `SHA256SUMS`. These checks trust GitHub and the release publisher. Disable **Update by itself** in Settings to stop checks. Package installs skip the updater. |
| [Mac cover art](app/src/native/mac/desk.rs) | When a Spotify track or episode plays, the app can send its identifier to Spotify to fetch the cover image. The audio stays on the Mac. |
| [Optional browser Spotify sign-in](app/src/web/spotify.rs) | Invited accounts can connect to Spotify for playback controls. Sharing tab audio works without connecting a Spotify account to Waveline. |
| [Website analytics](public/count.js) | The hosted site counts visits and selected interactions using self-hosted Umami. The desktop apps do not run that script. [Details and opt-out](https://wavelineapp.com/privacy.html). |

Windows lighting is optional. It can use Windows Dynamic Lighting, Razer Synapse or OpenRGB. [The lighting code](app/src/native/lamps.rs) connects to the lighting software on your own computer.

[Back to the README](README.md)
