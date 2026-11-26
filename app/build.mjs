import { mkdir, copyFile, readFile } from 'node:fs/promises';
import { execFileSync } from 'node:child_process';
const files = ['index.html', 'style.css', 'main.js', 'reader.mjs', 'sw.js', 'manifest.webmanifest', 'icon.svg'];
for (const file of ['main.js', 'reader.mjs', 'sw.js']) execFileSync(process.execPath, ['--check', file], { stdio: 'inherit' });
JSON.parse(await readFile('manifest.webmanifest', 'utf8'));
await mkdir('dist', { recursive: true });
for (const file of files) await copyFile(file, `dist/${file}`);
console.log('Built app/dist: deploy this folder to an HTTPS static host.');
