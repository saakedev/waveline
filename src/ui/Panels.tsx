import { AnimatePresence, motion } from 'motion/react';
import { listActions } from '@core/actions.js';
import { openConnect, panel, show, spotify, spotifyReady, useStudio } from '../studio';
import { Icon } from './icons';
import { Look } from './Look';
import { Queue } from './Queue';
import { Spotify } from './Spotify';

const slide = { initial: { opacity: 0, x: 40 }, animate: { opacity: 1, x: 0 }, exit: { opacity: 0, x: 40 }, transition: { duration: .38, ease: [.2, .8, .2, 1] as const } };

export function Panels() {
  useStudio();
  return (
    <AnimatePresence mode="wait">
      {panel && (
        <motion.aside key={panel} className="panel" aria-label={{ queue: 'Queue', look: 'Scenes and skins', keys: 'Shortcuts', spotify: 'Spotify' }[panel]} {...slide}>
          <button className="round quiet close" type="button" aria-label="Close" onClick={() => show(panel)}><Icon name="close" /></button>
          {panel === 'queue' ? <Queue /> : panel === 'look' ? <Look /> : panel === 'spotify' ? <Spotify /> : <Keys />}
        </motion.aside>
      )}
    </AnimatePresence>
  );
}

const KEYS: Record<string, string> = { ArrowUp: '↑', ArrowDown: '↓', ArrowRight: '→', ArrowLeft: '←', 'Shift+ArrowRight': 'Shift →', 'Shift+ArrowLeft': 'Shift ←', Escape: 'Esc' };
function Keys() {
  const groups = Map.groupBy(listActions().filter(action => action.keys), action => action.group);
  return (
    <>
      <h2>Shortcuts</h2>
      {[...groups].map(([group, actions]) => (
        <section key={group} className="keys">
          <h3>{group}</h3>
          <dl>{actions.map(({ id, label, keys }) => <div key={id}><dt>{label}</dt><dd>{keys!.slice(0, 1).map(key => <kbd key={key}>{KEYS[key] ?? key}</kbd>)}</dd></div>)}</dl>
        </section>
      ))}
      {/* For whoever runs this page. Everyone else sees a sign-in button once it is set up. */}
      <section className="keys">
        <h3>Setting up</h3>
        <p className="fine">Showing Spotify’s song names and queue needs a Client ID from a Spotify developer account.</p>
        <button className="chip lit" type="button" onClick={openConnect}><Icon name="spotify" />{spotify.status === 'on' ? 'Spotify is connected' : spotifyReady() ? 'Log in with Spotify' : 'Set up Spotify'}</button>
      </section>
    </>
  );
}
