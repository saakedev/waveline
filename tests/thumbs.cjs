// Draws the small pictures in the Scenes panel from the scenes themselves: node tests/thumbs.cjs [scene ...], or skins
// Each one is an exact moment of the bench's song, so it comes out the same on any computer. AT says which.
const { execFileSync } = require('node:child_process');
const { readFileSync, readdirSync } = require('node:fs');
const path = require('node:path');
const root = path.join(__dirname, '..');
const AT = { bloom: 34.1, cobra: 28.6, planet: 34.1, fever: 36.5, skull: 19.9, medusa: 29.2, moth: 32, sand: 34.1, strings: 19.9, throat: 23, lure: 28.9, swarm: 31, dolls: 28.1, crawl: 29.2, vessels: 39.8, melt: 19.9, shadows: 32, wrath: 23, mushrooms: 19.9, carousel: 34.1, stairs: 43, crowd: 33 };
// In the colours the scene opens in.
const LIGHT = Object.fromEntries([...readFileSync(path.join(root, 'src/stage/scenes/index.ts'), 'utf8').matchAll(/\{ id: '(\w+)'.*?light: '(\w+)'/g)].map(([, id, light]) => [id, light]));
const bench = (...args) => execFileSync(process.execPath, [path.join(root, 'tools/bench.mjs'), ...args, '--soon', '--size', '1280x720'], { encoding: 'utf8' });
if (process.argv[2] === 'skins') {
  bench(path.join(root, 'src/stage/scenes/planet.ts'), '--still', '30', '--each', 'skins', '--cells', path.join(root, 'public/skins'), '--out', path.join(root, 'shots/skins.jpg'));
  process.exit(0);
}
const ids = process.argv.slice(2).length ? process.argv.slice(2) : readdirSync(path.join(root, 'src/stage/scenes')).map(name => name.replace(/\.ts$/, '')).filter(id => id !== 'index');
for (const id of ids) {
  const out = bench(path.join(root, `src/stage/scenes/${id}.ts`), '--still', String(AT[id] ?? 34.1), '--light', LIGHT[id] ?? 'heat', '--out', path.join(root, `public/scenes/${id}.webp`));
  console.log(id, out.trim().split('\n').at(-1));
}
