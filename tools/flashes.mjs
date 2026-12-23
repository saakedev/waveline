// Films every scene through a real drop in every skin the autopilot may give it, and tests each film for flashing:
//   node tools/flashes.mjs <song> [--from 108] [--seconds 16] [--scenes planet,fever] [--skins all, own, or some by name] [--intensity 1] [--keep]
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
const flag = (name, usual) => { const i = args.indexOf(`--${name}`); return i < 0 ? usual : args[i + 1]; };
const only = flag('scenes', '');
const source = readFileSync(resolve(here, '../src/stage/scenes/index.ts'), 'utf8');
const every = [...readFileSync(resolve(here, '../src/stage/skins.ts'), 'utf8').matchAll(/^  skin\('(\w+)'/gm)].map(([, id]) => id);
const jobs = [...source.matchAll(/\{ id: '(\w+)'.*?light: '(\w+)'.*?wears: \[(.*?)\].*?\}/g)]
  .filter(([line, id]) => (only ? only.split(',').includes(id) : !line.includes('draft: true')))
  .flatMap(([, id, light, wears]) => [`own-${light}`, ...(flag('skins', '') === 'own' ? [] : flag('skins', '') === 'all' ? every : every.includes(flag('skins', '').split(',')[0]) ? flag('skins', '').split(',') : [...wears.matchAll(/'(\w+)'/g)].map(([, skin]) => skin))].map(skin => [id, skin]));
if (!jobs.length || (flag('skins', '') === 'all' && every.length < 2)) { console.log('Nothing to test: no such scene, or the skins could not be read.'); process.exit(1); }
const total = jobs.length;
const folder = resolve(here, '../shots/flashes');
mkdirSync(folder, { recursive: true });

const run = list => new Promise(done => {
  let said = '';
  const child = spawn(process.execPath, list, { windowsHide: true });
  child.stdout.on('data', part => { said += part; }); child.stderr.on('data', part => { said += part; });
  child.on('close', code => done({ code, said }));
});
const bad = [];
const work = async () => {
  for (let job; (job = jobs.shift());) {
    const [scene, skin] = job, film = resolve(folder, `${scene}-${skin}.mp4`);
    // An old film must not answer for one that could not be made, and one without beats is calmer than the real thing.
    rmSync(film, { force: true });
    const make = () => run([resolve(here, 'film.mjs'), args[0], '--scenes', scene, ...(skin.startsWith('own-') ? ['--light', skin.slice(4)] : ['--skins', skin]), '--from', flag('from', '108'), '--seconds', flag('seconds', '16'), '--intensity', flag('intensity', '.5'), '--size', '640x360', '--mbps', '6', '--out', film]);
    let made = await make();
    // The video encoder gives up now and then when many films are made at once.
    if (!existsSync(film)) made = await make();
    const { code, said } = await run([resolve(here, 'flash.mjs'), film]);
    console.log(`${scene} in ${skin}: ${said.trim().replace(/shots.*?mp4|[A-Z]:\S+mp4/, '')} ${[...made.said.matchAll(/held back, (.*)/g)].map(([, what]) => what).join('; ')}`);
    const beats = Number(made.said.match(/beats heard: (\d+)/)?.[1] ?? 0);
    const drop = Number(made.said.match(/hardest drop: ([\d.]+)/)?.[1] ?? 0), real = beats > 0 && drop > .4;
    if (!real) console.log(`${scene} in ${skin}: ${beats} beats and a drop of ${drop}, so this film proves nothing`);
    if (code || !real) bad.push(`${scene}/${skin}`); else if (!args.includes('--keep')) rmSync(film, { force: true });
  }
};
await Promise.all(Array.from({ length: Number(flag('at-once', 4)) }, work));
console.log(bad.length ? `\n${bad.length} of ${total} fail: ${bad.join(', ')}` : `\nall ${total} pass`);
process.exit(bad.length ? 1 : 0);
