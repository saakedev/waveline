import { useEffect, useRef } from 'react';
import { canHearComputer, closeGuide, guide, listenToComputer, listenToTab, useStudio } from '../studio';
import { Icon } from './icons';

const TROUBLE = {
  '': '',
  'no-sound': 'That tab came without its sound. Choose it again and switch on “Also share tab audio”.',
  'no-computer': 'The computer’s sound was left out. Choose the screen again and switch on “Also share system audio”.',
  cancelled: 'Nothing was shared. Choose when you are ready.',
  failed: 'This browser would not share the tab. Try again, or use Chrome or Edge.',
  ended: 'The sharing stopped. Choose again to carry on.',
};

// What the browser's own window will ask, shown before it opens.
export function Guide() {
  useStudio();
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (guide.open && !dialog.current?.open) dialog.current?.showModal();
    if (!guide.open) dialog.current?.close();
  }, [guide.open]);
  return (
    <dialog ref={dialog} className="guide" aria-labelledby="guide-title" onClose={() => { if (guide.open) closeGuide(); }} onClick={event => { if (event.target === dialog.current) closeGuide(); }}>
      {guide.open && (
        <div className="guide-inner">
          <button className="round quiet close" type="button" aria-label="Close" onClick={closeGuide}><Icon name="close" /></button>
          <h2 id="guide-title">Listen to a tab</h2>
          {guide.trouble && <p className="trouble" role="alert">{TROUBLE[guide.trouble]}</p>}
          <ol>
            <li>
              <p><strong>Start the music in another tab.</strong></p>
              <p className="links">
                {[['Spotify', 'https://open.spotify.com/'], ['YouTube Music', 'https://music.youtube.com/'], ['SoundCloud', 'https://soundcloud.com/']].map(([name, href]) => (
                  <a key={name} className="chip lit" href={href} target="_blank" rel="noopener noreferrer">Open {name}</a>
                ))}
              </p>
            </li>
            <li><p><strong>Come back and choose that tab.</strong> Your browser asks which one.</p></li>
            <li data-look={guide.trouble === 'no-sound' || undefined}>
              <p><strong>Leave the sound switched on.</strong> It is at the bottom of that window:</p>
              <p className="sample" aria-hidden="true"><Icon name="loud" /> Also share tab audio <i /></p>
            </li>
          </ol>
          <button className="big lit" type="button" onClick={() => void listenToTab()} autoFocus>Choose the tab</button>
          {canHearComputer && <p className="other">Music in an app instead? <button className="link" type="button" onClick={() => void listenToComputer()}>Hear this whole computer</button>. Pick your screen and switch on its sound.</p>}
          <p className="fine">Waveline only hears the sound. It drops the picture at once and saves nothing.</p>
        </div>
      )}
    </dialog>
  );
}
