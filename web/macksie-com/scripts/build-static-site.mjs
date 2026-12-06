import { cp, mkdir, readdir, rm, stat } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const source = path.resolve(here, '..');
const output = path.join(source, 'build');
const rootFiles = ['_headers', '_worker.js', 'index.html', 'offline.html', 'robots.txt', 'site.js', 'sitemap.xml', 'styles.css'];
const directories = ['charter', 'contact', 'join', 'privacy', 'roadmap', 'source', 'store', 'story', 'transmissions'];

await rm(output, { recursive: true, force: true });
await mkdir(output, { recursive: true });
for (const file of rootFiles) await cp(path.join(source, file), path.join(output, file));
for (const directory of directories) {
  await cp(path.join(source, directory), path.join(output, directory), { recursive: true });
}
const assetsOutput = path.join(output, 'assets');
await mkdir(path.join(assetsOutput, 'concepts'), { recursive: true });
await cp(path.join(source, 'assets/favicon.svg'), path.join(assetsOutput, 'favicon.svg'));
await cp(path.join(source, 'assets/concepts/macksie-home-v2.png'), path.join(assetsOutput, 'concepts/macksie-home-v2.png'));
const wardsSource = path.join(source, 'wards');
const wardsOutput = path.join(output, 'wards');
await mkdir(wardsOutput, { recursive: true });
for (const item of ['index.html', 'assets']) {
  await cp(path.join(wardsSource, item), path.join(wardsOutput, item), { recursive: true });
}
for (const entry of await readdir(wardsSource, { withFileTypes: true })) {
  if (entry.isDirectory() && entry.name !== 'assets') {
    await cp(path.join(wardsSource, entry.name), path.join(wardsOutput, entry.name), { recursive: true });
  }
}

const wardsDir = path.join(output, 'wards');
const wardEntries = (await readdir(wardsDir, { withFileTypes: true }))
  .filter((entry) => entry.isDirectory() && entry.name !== 'assets')
  .map((entry) => entry.name);
if (wardEntries.length !== 18) throw new Error(`Expected 18 Ward pages in build, found ${wardEntries.length}`);
for (const slug of wardEntries) {
  const page = path.join(wardsDir, slug, 'index.html');
  if (!(await stat(page)).isFile()) throw new Error(`Missing Ward entry page: ${slug}`);
}

let count = 0;
async function countFiles(directory) {
  for (const entry of await readdir(directory, { withFileTypes: true })) {
    if (entry.isDirectory()) await countFiles(path.join(directory, entry.name));
    else count++;
  }
}
await countFiles(output);
console.log(`Built ${count} static files for Cloudflare Pages (${wardEntries.length} Ward pages) at ${output}`);
