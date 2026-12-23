import { useEffect, useRef, useState } from 'react';
import { AnimatePresence, motion, MotionConfig } from 'motion/react';
import { Warning } from './ui/Warning';
import { audio, connect, engine, hearing, filesFromDrop, guide, hush, leaveTv, mountStage, note, panel, show, source, take, trip, tv, useStudio } from './studio';
import { Connect } from './ui/Connect';
import { Deck } from './ui/Deck';
import { Guide } from './ui/Guide';
import { Icon } from './ui/icons';
import { Mark } from './ui/Mark';
import { Panels } from './ui/Panels';
import { Hearing } from './ui/Spotify';
import { Title } from './ui/Title';
import { lightEdges } from './ui/torch';
import { app } from './desk';
import { Welcome } from './ui/Welcome';

const REST = 3200;

// Hides the controls while music plays and nobody reaches for them.
function useRest(allowed: boolean) {
  const [resting, setResting] = useState(false);
  useEffect(() => {
    if (!allowed) { setResting(false); return; }
    let timer = 0;
    const wake = () => {
      setResting(false);
      clearTimeout(timer);
      timer = window.setTimeout(() => {
        if (document.querySelector('.deck:hover, .top :hover') || document.activeElement?.matches(':focus-visible')) wake();
        else setResting(true);
      }, REST);
    };
    wake();
    const events = ['pointermove', 'pointerdown', 'keydown'] as const;
    for (const event of events) addEventListener(event, wake, { passive: true });
    return () => { clearTimeout(timer); for (const event of events) removeEventListener(event, wake); };
  }, [allowed]);
  return resting;
}

// In TV mode the picture is alone. A nudge of the mouse shows the way out for a moment.
function TvBar() {
  const [seen, setSeen] = useState(true);
  useEffect(() => {
    let timer = window.setTimeout(() => setSeen(false), 5000);
    const wake = () => { setSeen(true); clearTimeout(timer); timer = window.setTimeout(() => setSeen(false), 2500); };
    addEventListener('pointermove', wake, { passive: true });
    addEventListener('pointerdown', wake, { passive: true });
    return () => { clearTimeout(timer); removeEventListener('pointermove', wake); removeEventListener('pointerdown', wake); };
  }, []);
  return (
    <div className="tv-bar" data-seen={seen || undefined}>
      <p><kbd>←</kbd><kbd>→</kbd> scene <kbd>↑</kbd><kbd>↓</kbd> skin <kbd>Enter</kbd> play or pause{trip && <span>{trip.left} min of the trip left</span>}</p>
      <button className="chip lit" type="button" onClick={leaveTv}>Leave TV mode</button>
    </div>
  );
}

export function App() {
  useStudio();
  const canvas = useRef<HTMLCanvasElement>(null);
  const [dropping, setDropping] = useState(false);
  const [works, setWorks] = useState(true);
  const from = source();
  const resting = useRest(from !== 'rest' && audio.active && !panel && !guide.open && !connect.open && !hearing.open && !note);

  useEffect(() => {
    const off = mountStage(canvas.current!);
    setWorks(engine!.works);
    const dark = lightEdges();
    return () => { off(); dark(); };
  }, []);

  useEffect(() => {
    let depth = 0;
    const files = (event: DragEvent) => event.dataTransfer?.types.includes('Files');
    const enter = (event: DragEvent) => { if (files(event)) { event.preventDefault(); depth++; setDropping(true); } };
    const over = (event: DragEvent) => { if (files(event)) event.preventDefault(); };
    const out = () => { depth = Math.max(0, depth - 1); if (!depth) setDropping(false); };
    const drop = async (event: DragEvent) => {
      if (!event.dataTransfer?.files.length) return;
      event.preventDefault();
      depth = 0;
      setDropping(false);
      await take(await filesFromDrop(event.dataTransfer), panel !== 'queue');
    };
    const list = [['dragenter', enter], ['dragover', over], ['dragleave', out], ['drop', drop]] as const;
    for (const [name, handler] of list) addEventListener(name, handler as EventListener);
    return () => { for (const [name, handler] of list) removeEventListener(name, handler as EventListener); };
  }, []);

  return (
    <MotionConfig reducedMotion="user">
      <div className="app" data-source={from} data-resting={resting || undefined} data-panel={panel || undefined} data-tv={tv.on || undefined}>
        <canvas ref={canvas} className="stage" aria-hidden="true" />
        {!works && <p className="no-gl">This browser cannot draw the stage because WebGL 2 is off. The music still plays.</p>}
        <header className="top" data-tauri-drag-region={app ? true : undefined}>
          <a className="brand" href="./" aria-label="Waveline, start"><Mark live /><span>Waveline</span></a>
          <button className="round quiet" type="button" aria-label="Shortcuts" title="Shortcuts (?)" aria-expanded={panel === 'keys'} onClick={() => show('keys')}><Icon name="keys" /></button>
          {app && (
            <div className="window">
              <button type="button" tabIndex={-1} aria-label="Minimize" onClick={app.minimize}><Icon name="minimize" /></button>
              <button type="button" tabIndex={-1} aria-label="Maximize or restore" onClick={app.maximize}><Icon name="maximize" /></button>
              <button type="button" tabIndex={-1} aria-label="Close" onClick={app.close}><Icon name="close" /></button>
            </div>
          )}
        </header>
        <main>
          <AnimatePresence>{from === 'rest' && <Welcome key="welcome" />}</AnimatePresence>
          <Title />
        </main>
        <Panels />
        <AnimatePresence>{from !== 'rest' && <Deck key="deck" />}</AnimatePresence>
        <Guide />
        <Connect />
        <Hearing />
        {tv.on && <TvBar />}
        <Warning />
        <div className="notes" role="status">
          <AnimatePresence mode="wait">
            {note && (
              <motion.p key={note.id} data-kind={note.kind} initial={{ opacity: 0, y: 12 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -8 }} transition={{ duration: .25 }}>
                {note.text}
                {note.action && <button type="button" onClick={() => { note?.action?.run(); hush(); }}>{note.action.label}</button>}
              </motion.p>
            )}
          </AnimatePresence>
        </div>
        {dropping && <div className="drop"><p>Drop to play</p></div>}
      </div>
    </MotionConfig>
  );
}
