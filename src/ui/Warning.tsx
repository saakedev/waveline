// Before the lights go out: what this can do to some people, asked once.
import { useEffect, useRef } from 'react';
import { goDark, stayLight, warning, useStudio } from '../studio';

export function Warning() {
  useStudio();
  const dialog = useRef<HTMLDialogElement>(null);
  const open = Boolean(warning.before);
  useEffect(() => { if (open && !dialog.current?.open) dialog.current?.showModal(); }, [open]);
  if (!open) return null;
  return (
    <dialog ref={dialog} className="guide" aria-labelledby="warning-title" onClose={stayLight}>
      <div className="guide-inner">
        <h2 id="warning-title">Flashing lights</h2>
        <p>This moves and changes colour fast, and a dark room makes that stronger. Waveline holds back flashing across the screen, but that can’t rule out a seizure in someone with photosensitive epilepsy, even someone who has never had one.</p>
        <p>Check with everyone in the room. If anyone feels dizzy or strange, look away and turn a light on.</p>
        <div className="row">
          <button className="big lit" type="button" onClick={goDark}>{warning.before === 'tv' ? 'Start TV mode' : 'Show on another screen'}</button>
          <button className="chip lit" type="button" onClick={() => dialog.current?.close()}>Not now</button>
        </div>
      </div>
    </dialog>
  );
}
