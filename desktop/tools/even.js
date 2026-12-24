// node even.js <film.mp4>...: how much changes from each picture to the next one. In an even movement the numbers go up and down
// slowly. A picture that stands still in the middle of one, or a sudden jump, is a fault (or a cut, or a press that starts something).
const { execFileSync } = require('child_process');
for (const film of process.argv.slice(2)) {
  const filter = 'tblend=all_mode=difference,signalstats,metadata=print:key=lavfi.signalstats.YAVG:file=-';
  const text = execFileSync('ffmpeg', ['-v', 'error', '-i', film, '-vf', filter, '-f', 'null', '-'], { encoding: 'utf8', maxBuffer: 1 << 28 });
  const change = text.split('\n').filter(line => line.includes('YAVG=')).map(line => +line.split('=')[1]);
  const at = n => `${(n / 60).toFixed(2)} s`;
  const jumps = [], stills = [];
  for (let n = 2; n < change.length - 2; n++) {
    const near = [change[n - 2], change[n - 1], change[n + 1], change[n + 2]].sort((a, b) => a - b);
    const usual = (near[1] + near[2]) / 2;
    if (change[n] > 4 * usual + 0.35) jumps.push(`${at(n)} (${change[n].toFixed(2)} among ${usual.toFixed(2)})`);
    if (Math.min(change[n - 1], change[n + 1]) > 0.25 && change[n] < usual / 4) stills.push(`${at(n)} (${change[n].toFixed(2)} among ${usual.toFixed(2)})`);
  }
  console.log(`${film}: ${change.length + 1} pictures\n  still in the middle of a movement: ${stills.join(', ') || 'none'}\n  jumps: ${jumps.join(', ') || 'none'}`);
}
