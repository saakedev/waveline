# What changed

Windows and recent portable Linux builds can update themselves. On a Mac, download the new app. On Debian and Ubuntu, install the new package. The website updates separately.

## 1.6.3: The right song

**Your music comes first**

- Play a song while a stream or a talk is open and Waveline goes to the song, whichever was there first. Play, pause, next and back work on the player you see, and only the buttons it can do are there.
- On Linux, Waveline now hears one app at a time. A stream in another window no longer gets mixed into your song. The bar says what it hears: **Hearing Spotify**.
- Click the song for **Now playing**: its cover, a button that opens the player, and the last 30 songs since you opened Waveline. Your own queue shows up when you play your own files.

**The music**

- Waveline notices far more of the big moments in a song: when the bass comes back, when a chorus opens, when everything hits after a gap. It also reacts to them sooner.
- It tells a big moment from a small one, so a scene can answer each with the right strength.
- It reacts to the same moments on slow and fast screens, and however strong you set the picture.
- Soft songs move the picture more, with the voice and the touch of the keys.

**Crowd**

- The floor now rolls up until it closes over your head, all the way round, with no gap.
- Before a big drop the crowd gets low and leaves you alone on an empty floor under one lamp. Then they all rush in.
- The stage lights now fall on the people. You can see their shirts, their hair and their skin in the colours of the lamps.
- In quiet songs, small lights go up across the room one by one.
- Spooky mode is calmer here: one dancer at a time may look over their shoulder at you.

**Settings**

- The ten things people change most are in front. Scenes, skins and trails open as pictures, and the scene behind changes as you pick. Everything else is under **More**.
- **Hold still** is called **Freeze picture** now, and each switch says what you will see.
- TV mode has larger hints and tells you the name of the scene or skin you switch to.
- **Stop listening** moved from the bar into **Listen to**, because nobody could tell what the X would stop.

**Linux and Windows**

- After an update on Linux, **Restart now** opens the new version in the same place, with your song where it was. It never restarts by itself.
- `Waveline-Setup.exe --silent` installs on Windows without opening the window.

## 1.6.2: Catch the next drop

**The music**

- A long bass break used to hide a shorter one later in the song. Waveline now hears both. It learns how strong the bass usually is, so a soft pickup can lead into the real hit.
- When the bass rests in the same place every couple of bars, the scene keeps dancing through the pattern. Pausing a song no longer builds up a drop.

**Your songs and controls**

- A broken file or a loop of linked folders no longer gets in the way of adding the other songs. If a saved queue is unreadable, the desktop app keeps a recovery copy beside it. Clearing the queue on purpose still works.
- In narrow windows, long titles make room for the controls. Questions keep their answers in reach even when the text needs to scroll. On the web you can scroll a panel with a finger.

**Linux**

- Control songs you opened in Waveline with your keyboard or desktop player controls. Open another file from the file manager and it goes to the same window.
- Drop songs into a Wayland window. The queue keeps moving when the window is out of sight.
- Waveline remembers the window size and can use the fonts on your computer for song titles. Full screen and a second screen can keep the display awake.
- Playback and listening reconnect when the sound server restarts. Portable updates also work when your home directory is a symbolic link.

## 1.6.1: When the bass comes back

**The music**

- Waveline listens for how long the bass has been away. A short gap between kicks keeps the groove going. A long break gives the returning bass more weight.
- Planet keeps dancing. Its rings flare on accents and fade to a thread, even when a note holds.
- In Crowd, dancers bend their knees, jump and land at different times. A big drop curls the floor around you. Switch on **Spooky mode** and watch who turns around.
- Strings draws the left and right channels into a ribbon. Melt gathers into a bead of glass and breaks apart. Light runs down the steps in Stairs.

**The controls**

- Press **L** for Scenes. Pick a skin again to take it off, or choose **Bare**. **Auto-switch scenes and skins** shows how long each scene can last.
- Choose **Gentle motion** in **Mix** for smaller camera movements. The browser also follows your device’s reduced motion setting.
- Haunted, Séance, Cursed tape and Bloodbath leave more of the planet visible. Autopsy keeps its etched lines with less shimmer on small screens.

**Your library and Linux**

- Large queues open faster, including shuffled queues. Adding a folder and saving the queue take less work.
- The Linux player wakes up less often when idle. Portable Linux builds can check for updates without interrupting playback. The new version opens next time.
- If you downloaded the original Linux 1.6 archive, download and unpack 1.6.1 once. Keep the hidden `.waveline-portable` file beside `waveline`. [How Linux updates work](https://github.com/saakedev/waveline/blob/v1.6.1/app/linux/README.md#updates).

## 1.6: The planet has a body

**New**

- The planet has weight. A kick runs over its ground as a wave, a bass note pushes all of it, dust is thrown up and falls back, and a drop knocks it off its path until it finds its way back. It has land and sea now, a day side and a night side, and rings that swing after it.
- Waveline hears your music in a new way, written from the ground up. It knows a kick from a bass note, a snare from a hi-hat, and a tune from noise, and each of them does something of its own to the planet.
- It counts along. It knows the beat before it comes, and keeps it when the drums stop for a while.
- Waveline for Linux, as a package for Ubuntu and Debian and as an archive for the others. It is brand new and was only tried on GitHub’s computers, so [tell me](https://github.com/saakedev/waveline/issues/new/choose) what breaks.

**Better**

- A quiet song fills the picture like a loud one.
- It moves the same on every screen, whether yours shows 60 pictures a second or 180.
- The number of beats a minute is right far more often for your own songs, and stays when you pause.
- The melody arrives sooner in the picture.

**Good to know**

- Songs saved at a very low quality, 22 kHz and less, only move the planet with their kicks and their beat.
- On a Mac and on Linux a new version is a new download.

## 1.5.1: Spotify cover privacy on Mac

- Waveline now asks Spotify for a cover only when the player shows that Spotify track or episode. Playing your own file no longer triggers a cover request for a song playing in the background.
- Cover images must come from Spotify’s image servers. Waveline follows no redirects and ignores late artwork for a different song.
- On a Mac, download `Waveline.dmg` again to get the fix. The Windows version keeps its existing cover handling.

## 1.5: On a Mac

**New**

- Waveline for the Mac. It is for Macs with Apple silicon, an M1 or anything newer, on macOS 14.2 or newer. It hears whatever the Mac plays, or Spotify alone, with nothing else to install, and shows the name and cover of the song. It plays your own songs and puts the planet behind your desktop icons, on every screen. The menu bar, the small player, a second screen and the TV are there too. [How to open it the first time](https://github.com/saakedev/waveline#on-a-mac).
- Not on a Mac yet: starting with the Mac, updating itself, saving clips, taking the screen when you walk away, and glowing keyboards.
- It is brand new. It has run on one M1 and on GitHub's Macs, not yet with a real Spotify and not yet with a second screen. [Tell me](https://github.com/saakedev/waveline/issues/new/choose) what breaks.

**Better**

- A small window keeps the greeting whole. The headline stays under the name, and in a low window the sentence under it makes way first.
- A message no longer lies on top of the headline in a narrow window. The words step aside for as long as it stays.
- In the narrowest window on Windows the name beside the logo makes way, so Settings stands free.

## 1.4.1: Less blinking

**Fixed**

- A panel or a question that was opened and closed very fast made the picture under it flash, up to five times a second. Whatever is closed now waits half a second before it comes back.

## 1.4: In the crowd

**Better**

- The Crowd is all new. Dark figures in front of the stage lights, and you stand right among them. They dance to your song: the drum is in their knees, the snare brings their hands together, and on the drop every arm goes up.
- Nobody in the Crowd turns round and stares at you any more. Feeling spooky? Then a few still do, slowly.

## 1.3: Plug anything in

**New**

- Listen to anything that is plugged in: a mixer, a turntable, a guitar, or one pair of speakers out of many. Press **O** and pick it. It waits for it when it is unplugged, and goes on with it next time. Only a microphone never opens by itself.
- On [wavelineapp.com](https://wavelineapp.com/) the planet is an instrument now. Touch it.
- Feeling spooky? Somebody may now stand in the picture in the normal window too. Rarely, and only if you switched it on.

**Better**

- The planet waits calmly now. Two slow rings, no jumping about before the music starts.
- The website says what Waveline works with, and has one large button instead of five small ones.

## 1.2: Updates by itself

**New**

- Waveline keeps itself up to date. A new version moves in when you close it, open it or have left it alone for a while, and never during a song. You can switch that off in Settings.
- The planet dances while it waits for your music, and always greets you first.
- The logo is bigger, and moves all the time.

**Better**

- An update is downloaded and checked in full before the old version is touched.
- Installing over the very first Waveline for Windows clears away the 250 MB it left behind.
- A new start page, with everything the app does shown live.

## 1.1: The planet is the star

**New**

- Living wallpaper: Waveline behind your icons, moving with whatever plays.
- Missed something good? Press **B** once to switch it on. From then on **B** saves the 30 seconds that just happened.
- A small player that floats on top of everything else.
- Walk away while music plays and it gets the whole screen.
- Your keyboard and mouse glow along, through Windows, Razer Synapse or OpenRGB.
- "Feeling spooky?" is a switch now. Off, and nobody comes.

**Better**

- Only the good scenes are left. Sixteen are out until they are good enough.
- Changing scenes and skins quickly no longer mixes up their colours.

## 1.0: The first one

- 21 scenes and 31 skins that follow the beat, the build-up and the drop.
- The app hears everything your computer plays, or only one app, such as Spotify.
- TV mode, and clips of fifteen seconds.
