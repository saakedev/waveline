import { motion } from 'motion/react';
import { askForTab, canShareTab, inApp, listenToComputer, elsewhere, library, listenToMic, logIn, openFiles, playDemo, player, playSpotify, show, spotify, spotifyReady, useStudio } from '../studio';
import { Icon } from './icons';

// Only there when a build says where the app can be had, and only for somebody who could run it.
const APP = !inApp && /Windows/.test(navigator.userAgent) ? import.meta.env.VITE_APP as string | undefined : undefined;

export function Welcome() {
  useStudio();
  // Songs from an earlier visit are still in the queue.
  const last = library.current?.kind === 'file' ? library.current : null;
  const hears = canShareTab || inApp;
  const withSpotify = canShareTab && spotifyReady();
  const known = spotify.status === 'on';
  const away = elsewhere();
  return (
    <motion.section className="welcome" aria-label="Start" exit={{ opacity: 0, filter: 'blur(14px)', scale: 1.02 }} transition={{ duration: .55, ease: [.3, 0, .2, 1] }}>
      <div className="pitch">
        <h1>See what you’re hearing.</h1>
        <p>{inApp
          ? 'Play music in any app, and Waveline turns this computer’s sound into light as it happens.'
          : canShareTab
          ? 'Play music in any tab, share that tab, and Waveline turns its sound into light as it happens.'
          : 'Open a song or let the microphone listen, and Waveline turns the sound into light as it happens.'}</p>
      </div>
      <div className="ways">
        {inApp && (
          <button className="way first lit" type="button" onClick={() => void listenToComputer()}>
            <Icon name="loud" />
            <span><strong>Listen to this computer</strong><small>Spotify, YouTube, games: all of it</small></span>
          </button>
        )}
        {canShareTab && (
          <button className="way first lit" type="button" onClick={askForTab}>
            <Icon name="tab" />
            <span><strong>Listen to a tab</strong><small>Spotify, YouTube, whatever is playing</small></span>
          </button>
        )}
        {withSpotify && away && (
          <button className="way lit" type="button" onClick={() => void playSpotify({ move: true })}><Icon name="next" /><span className="cut"><strong dir="auto">Move “{away.track.title}” here</strong></span></button>
        )}
        {withSpotify && (
          <button className="way lit" type="button" disabled={spotify.status === 'signing-in'} onClick={known ? () => show('spotify') : logIn}>
            <Icon name="spotify" /><span className="cut"><strong>{known ? 'Play from Spotify' : 'Log in with Spotify'}</strong>{!known && <small>Invited accounts only for now</small>}</span>
          </button>
        )}
        <button className={hears ? 'way lit' : 'way first lit'} type="button" onClick={() => openFiles()}><Icon name="file" /><span><strong>Open your music</strong></span></button>
        <button className="way lit" type="button" onClick={listenToMic}><Icon name="mic" /><span><strong>Use the microphone</strong></span></button>
        {last
          ? <button className="way lit" type="button" onClick={() => void player.play()}><Icon name="play" /><span className="cut"><strong dir="auto">Play “{last.title}”</strong></span></button>
          : <button className="way lit" type="button" onClick={() => playDemo()}><Icon name="play" /><span><strong>Play a demo</strong></span></button>}
        {APP && <a className="way lit" href={APP} download title="Hears everything this computer plays, with nothing to share"><Icon name="get" /><span><strong>Get the app for Windows</strong></span></a>}
        <p className="fine">{inApp ? 'The sound never leaves this computer.' : canShareTab ? 'The sound never leaves this browser.' : 'The sound never leaves this browser. Listening to other tabs needs Chrome or Edge on a computer.'}</p>
      </div>
    </motion.section>
  );
}
