import { useEffect, useMemo, useRef, useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { engine, on, tv, useStudio } from '../studio';
import { Icon } from './icons';

const STAYS = 5200;
const STAYS_ON_TV = 9000;

// The name of the song as it starts, every letter lit by its own pitch, then out of the way.
export function Title() {
  useStudio();
  const now = on();
  const track = now?.item ?? null;
  const [shown, setShown] = useState<string | null>(null);
  useEffect(() => {
    if (!track) return;
    setShown(track.id);
    const timer = setTimeout(() => setShown(null), tv.on ? STAYS_ON_TV : STAYS);
    tv.screen?.setTitle({ title: track.title, artist: track.artist });
    return () => clearTimeout(timer);
  }, [track?.id]);
  return <AnimatePresence>{track && shown === track.id && <Card key={track.id} title={track.title} artist={track.artist} plain={now?.kind === 'spotify'} />}</AnimatePresence>;
}

// Spotify asks for its song names to stay plain and readable, so those do not flicker.
function Card({ title, artist, plain }: { title: string; artist: string; plain: boolean }) {
  const box = useRef<HTMLHeadingElement>(null);
  const words = useMemo(() => {
    // Joined scripts must stay whole, so only letters that stand alone are lit one by one.
    const apart = /^[\p{Script=Latin}\p{Script=Cyrillic}\p{Script=Greek}\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}\p{N}\p{P}\p{S}\s]*$/u.test(title);
    return title.split(/\s+/).map(word => (apart ? [...new Intl.Segmenter().segment(word)].map(({ segment }) => segment) : [word]));
  }, [title]);
  useEffect(() => {
    if (plain) return;
    const letters = [...box.current!.querySelectorAll<HTMLElement>('i')];
    const lit = new Float32Array(letters.length);
    return engine?.onFrame(frame => {
      letters.forEach((letter, i) => {
        const band = Math.round((i + .5) / letters.length * 60);
        const aim = Math.min(1, frame.lift[band] * 1.6 + frame.spectrum[band] * .25);
        lit[i] += (aim - lit[i]) * (aim > lit[i] ? .5 : .1);
        letter.style.opacity = (.3 + lit[i] * .7).toFixed(2);
      });
    });
  }, [words, plain]);
  return (
    <motion.div className="title" aria-hidden="true" initial={{ opacity: 0, filter: 'blur(18px)' }} animate={{ opacity: 1, filter: 'blur(0px)' }} exit={{ opacity: 0, filter: 'blur(18px)' }} transition={{ duration: .9 }}>
      <h2 ref={box} data-long={title.length > 22 || undefined}>
        {words.map((word, w) => <span key={w}>{word.map((letter, l) => <i key={l}>{letter}</i>)}{' '}</span>)}
      </h2>
      {artist && <p>{plain && <Icon name="spotify" />}{artist}</p>}
    </motion.div>
  );
}
