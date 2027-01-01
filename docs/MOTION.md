# How a song becomes movement

A listener should be able to point at the moment a sound changed the picture. A kick can move a knee in a fraction of a second. A crowd needs longer to jump and land. A whole room bending around the camera should be rare enough that you notice the room has changed.

## The part you can predict

The planet is a good anchor because its outline stays recognizable across very different songs. A faint orbit gives the eye a path to follow. The traveling crests should flare on an attack and fade while a sustained note is still audible. A constantly bright ring spends the contrast the next beat needs.

The physics has several clocks. A strike changes velocity. A spring pulls the body back toward its resting shape, and damping dissipates the energy. The planet integrates motion in 1/240-second steps, so a slower display can take several small steps together. A ring farther out revolves more slowly. The useful test is to hold a tone after a single attack. The body can keep moving as the bright ring subsides.

## The part you can feel

A bass return is a change in context. Listen to the recent low end while the rest of the mix continues. A brief dip between regular kicks means something different from a break that lasts more than a beat. A strong attack earns a little time to prove that there is a bass note behind it. The real-time path can do this without knowing a track or its metadata. A known track can also have a forecast.

This distinction draws on [spectral novelty](https://www.audiolabs-erlangen.de/resources/MIR/FMP/C6/C6S1_NoveltySpectral.html) and research on [locating dance-music drops](https://aes.org/publications/elibrary/elibrary-page/?id=17900). No detector can know a listener’s interpretation of every transition. The regression tests protect specific examples and counterexamples.

In Crowd, let the music establish a shared pulse. Distribute weight, timing and effort across bodies. One person lands as a neighbor is still coming up. Small departures from a predictable rhythm give the dance character. Witek and colleagues found that participants in [their groove study](https://journals.plos.org/plosone/article?id=10.1371%2Fjournal.pone.0094446) most wanted to move with intermediate syncopation. The idea of varying the dancers is a design inference from that work.

A drop means more when the room has waited for it. In Crowd the dancers get low and leave an empty piece of floor round you. One lamp is left, and it draws in while hands go up one by one. On the last beat even that lamp is out. Then they all rush in and the floor rolls up until it closes overhead. In a quiet song small lights come on across the room during the wait, and the ring is full of them.

## The part you did not expect

A figure turns around in a room where everyone faces the stage. The camera moves. That figure stays interested in you. Once the crowd has established what is ordinary, it takes a small violation to make the room feel wrong. The [Freud Museum’s account of the uncanny](https://www.freud.org.uk/2019/09/18/the-uncanny/) offers one way to read this. The figure is more interesting when you are allowed to notice it yourself. Eye contact here is a visual effect calculated from the virtual camera. It does not access a viewer’s camera.

The timing is part of the effect. In Spooky mode at most one dancer at a time looks over their shoulder, keeps dancing, and turns back. There are long gaps between them. For a different lens on what a gaze can communicate, see [Hietanen’s review of eye contact](https://www.frontiersin.org/journals/psychology/articles/10.3389/fpsyg.2018.01587/full). These are choices for the scene. Listeners can experience them differently.

## Three ways to draw a line

**Strings** uses the two channels of the latest 1,024 samples. It looks for a short stretch that best matches the previous picture, scoring left against left and right against right. That keeps a held note from jumping, even when the channels are opposite in phase. Each channel becomes 64 points. A kick sends two pulses toward the ends of the string. They reverse sign on reflection. When the bass goes missing the braid contracts and its waveform becomes legible. The loop takes inspiration from [stereo oscilloscope drawing](https://oscilloscopemusic.com/info/about/).

**Melt** draws a bright line in the reflection of a moving drop. Its surface has four oscillations with two through five lobes. The relative frequencies follow the [Rayleigh model for an oscillating drop](https://pure.tue.nl/ws/portalfiles/portal/53358500/art_3A10.1007_2Fs00348_016_2284_8.pdf#page=3). Waveline sets the two-lobe frequency to 1.25 Hz and scales the others by `sqrt(n × (n − 1) × (n + 2) / 8)`. Smaller ripples fade first. Droplet separation has its own spring. The frequencies and damping are tuned for a visible gesture, with no attempt to simulate a particular liquid.

**Stairs** uses the edges of the landings as lines. Light moving down the shaft makes depth readable before the camera follows. The center stays open so the eye can follow the next landing through the turn.

## What the detector can miss

The listener compares the first 14 spectral bands with the bass level it has learned for this song. It watches the rest of the spectrum too. A gap in the bass while a voice or hi-hat continues can build anticipation. A pause in the entire mix cannot. A long break stops setting the threshold for the next one, so a shorter break can still register later.

A return needs a second observation of the note. Where the bass only faded partway, an accent has to get close to the earlier level before it counts. This takes a little longer. A single strong kick with a long tail can still trigger an early response. The first rest in a repeating pattern can fool the detector before it learns the pattern. A much softer bass line after a break can go unnoticed.

To check the timing, run `cargo run --locked --release -p bench -- returns --at 60` and repeat with `--other`. The second set changes the keys, tempos and instruments. Both sets use generated test signals with marked return times. Count missed returns, extra responses and delay separately. Check a rendered scene as well, since an extra response matters more when it moves the camera.

## How to judge the result

- On a steady groove, look for repeated movement at the right scale. A phrase should still have somewhere bigger to go.
- On a breakdown, check what disappears. Watch the silhouette, the amount of empty space and how long it takes for the previous motion to settle.
- On the return, follow the order of events from sound to movement to recovery. Watch for a second unwanted impact when a file forecast catches up with live detection.
- Compare a small portrait window with a wide display. The current skin, Bare, and the movement controls should remain easy to find.
- Check the same passage with Gentle motion and with the browser’s reduced-motion preference. Keep the flash guard enabled. A passing test describes the tested sequence only.
