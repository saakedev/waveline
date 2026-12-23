import { useEffect, useRef, useState } from 'react';
import { choose, closeConnect, connect, panel, say, settings, show, spotify, spotifyReady, useStudio } from '../studio';
import { Icon } from './icons';

const TROUBLE: Record<string, string> = {
  cancelled: 'Nothing was connected. Log in again when you are ready.',
  mismatch: 'That login took too long or began in another tab. Try once more.',
  'not-invited': 'That Spotify account is not on the guest list. The person who runs this Waveline can add it by the email address you use for Spotify.',
  premium: 'Spotify only allows this for Premium accounts.',
  'signed-out': 'Spotify ended this login. It does that every six months. Log in again to carry on.',
  quota: 'This Spotify app has used up its share for now. Try again later.',
  offline: 'Spotify could not be reached. Check your connection and try again.',
  busy: 'Spotify is busy. Try again in a moment.',
};

const back = new URL('.', location.href.split(/[?#]/)[0]).href;

export function Connect() {
  useStudio();
  const dialog = useRef<HTMLDialogElement>(null);
  const [id, setId] = useState(settings.spotify);
  const [setup, setSetup] = useState(false);
  useEffect(() => {
    if (connect.open && !dialog.current?.open) dialog.current?.showModal();
    if (!connect.open) dialog.current?.close();
  }, [connect.open]);
  const ready = spotifyReady() && !setup;
  const done = spotify.status === 'on';
  return (
    <dialog ref={dialog} className="guide" aria-labelledby="connect-title" onClose={() => { if (connect.open) closeConnect(); }} onClick={event => { if (event.target === dialog.current) closeConnect(); }}>
      {connect.open && (
        <div className="guide-inner">
          <button className="round quiet close" type="button" aria-label="Close" onClick={closeConnect}><Icon name="close" /></button>
          <h2 id="connect-title">{done ? 'Spotify is connected' : ready ? 'Log in with Spotify' : 'Set up Spotify'}</h2>
          {spotify.problem && TROUBLE[spotify.problem] && <p className="trouble" role="alert">{TROUBLE[spotify.problem]}</p>}
          {done ? (
            <>
              <p>Pick from your playlists or search for any song, and it plays right here.</p>
              <button className="big lit" type="button" autoFocus onClick={() => { closeConnect(); if (panel !== 'spotify') show('spotify'); }}>Choose something to play</button>
              <button className="chip lit" type="button" onClick={() => spotify.signOut()}>Disconnect</button>
            </>
          ) : ready ? (
            <>
              <p>Your playlists, your liked songs and everything else on Spotify, played right here.</p>
              <button className="big lit" type="button" autoFocus disabled={spotify.status === 'signing-in'} onClick={() => void spotify.signIn()}><Icon name="spotify" />Log in with Spotify</button>
              <p className="fine">Needs Spotify Premium and a place on the guest list, which holds five friends. You log in on Spotify’s own page, so Waveline never sees your password. Spotify also shows it your name and email because its player insists; Waveline doesn’t keep them.</p>
              <button className="link" type="button" onClick={() => setSetup(true)}>Use a different Spotify app</button>
            </>
          ) : (
            <>
              <p>Spotify wants every site to have its own free app entry. It takes about three minutes, once.</p>
              <ol>
                <li><p><strong>Open <a href="https://developer.spotify.com/dashboard" target="_blank" rel="noopener noreferrer">Spotify’s developer dashboard</a></strong> with your Premium account and choose Create app.</p></li>
                <li>
                  <p><strong>Name it, and paste this as the Redirect URI.</strong> It must match to the last slash.</p>
                  <p className="field"><input readOnly value={back} aria-label="Redirect address" onFocus={event => event.target.select()} />
                    <button className="chip lit" type="button" onClick={() => void navigator.clipboard.writeText(back).then(() => say('Copied.'), () => say('Select the address and copy it by hand.'))}>Copy</button></p>
                </li>
                <li>
                  <p><strong>Save, then paste its Client ID here.</strong></p>
                  <form className="field" onSubmit={event => {
                    event.preventDefault();
                    const next = id.trim();
                    if (!/^[0-9a-f]{32}$/i.test(next)) { say('A Client ID is 32 letters and numbers. It is on the app’s own page.', { kind: 'problem' }); return; }
                    choose('spotify', next);
                    setSetup(false);
                  }}>
                    <input value={id} onChange={event => setId(event.target.value)} placeholder="Client ID" aria-label="Client ID" autoComplete="off" spellCheck={false} />
                    <button className="chip lit" type="submit">Use it</button>
                  </form>
                </li>
              </ol>
              <p className="fine">To let friends in, add them in the app’s User Management tab with their name and Spotify email. Five at most.</p>
              {setup && <button className="link" type="button" onClick={() => setSetup(false)}>Back</button>}
            </>
          )}
        </div>
      )}
    </dialog>
  );
}
