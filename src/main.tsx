import '@fontsource-variable/mona-sans/wdth.css';
import './app.css';
import { createRoot } from 'react-dom/client';
import { App } from './App';

// Nobody should see the words change their letters. If those take too long, the words come without them.
const dressed = () => { document.documentElement.dataset.dressed = 'true'; };
void Promise.race([document.fonts.load('600 40px "Mona Sans Variable"'), new Promise(done => setTimeout(done, 1200))]).then(dressed, dressed);

createRoot(document.getElementById('root')!).render(<App />);
