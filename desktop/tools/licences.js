// Writes whose work is inside the program: src/look/settings/licences.txt (every crate with its licence) and ofl.txt (the licence of the
// letters under the copyright lines that stand in their own files); and LICENCES.txt, the whole texts of all licences, which goes to
// people together with the program: most of them ask for that. Again after a change of Cargo.lock or of fonts/:
//   ./build.sh metadata --format-version 1 --filter-platform x86_64-pc-windows-msvc > <file>
//   node tools/licences.js <file> src/look/settings/ofl.txt
const fs = require("fs"), path = require("path");
const [meta, ofl] = process.argv.slice(2);
const here = path.join(__dirname, "..");
const out = path.join(here, "src/look/settings");

const all = JSON.parse(fs.readFileSync(meta, "utf8"));
const packages = new Map(all.packages.map((p) => [p.id, p]));
const nodes = new Map(all.resolve.nodes.map((n) => [n.id, n]));
const seen = new Set();
const go = (id) => {
  if (seen.has(id)) return;
  seen.add(id);
  for (const d of nodes.get(id).deps) {
    // What is only for tests is not in the program; what is for other systems, cargo has left out.
    if (d.dep_kinds.some((k) => k.kind !== "dev")) go(d.pkg);
  }
};
go(all.packages.find((p) => p.name === "orbit-desktop").id);
// Everything but our own: a crate that lies in vendor/ has no source either, but its author is somebody else.
const parts = [...seen].map((id) => packages.get(id)).filter((p) => !p.name.startsWith("orbit-"));
const lines = parts
  .map((p) => `${p.name} ${p.version}\t${(p.license || "see its page").replace(/\s*\/\s*/g, " OR ")}`);
lines.sort((a, b) => a.toLowerCase().localeCompare(b.toLowerCase()));
fs.writeFileSync(path.join(out, "licences.txt"), lines.join("\n") + "\n");

// The texts lie in the folders of the crates. Many are the same but for spaces and the ends of lines: each stands there once.
const texts = new Map(), without = [];
for (const p of parts) {
  const folder = path.dirname(p.manifest_path), name = `${p.name} ${p.version}`;
  const files = fs.readdirSync(folder, { withFileTypes: true }).filter((e) => e.isFile() && /^(licen[cs]e|copying|copyright|notice|unlicense)/i.test(e.name));
  if (!files.length) without.push(`${name}  (${p.license || "see its page"})`);
  for (const file of files) {
    const text = fs.readFileSync(path.join(folder, file.name), "utf8").replace(/\r/g, "").trim();
    const key = text.replace(/\s+/g, " ");
    if (!texts.has(key)) texts.set(key, { text, names: new Set() });
    texts.get(key).names.add(name);
  }
}
const rule = "=".repeat(100);
const whole = [...texts.values()].sort((a, b) => b.names.size - a.names.size).map(({ text, names }) => `${rule}\n${[...names].sort().join(", ")}\n${rule}\n\n${text}\n`);
const intro = "Orbit Reader contains the work of many people. These are the licences of all parts, each text once under the names of the parts it belongs to.\n";
const rest = `${rule}\nThese parts bring no text of their own; the texts of the licences named here stand above.\n${rule}\n\n${without.sort().join("\n")}\n`;
fs.writeFileSync(path.join(here, "LICENCES.txt"), [intro, ...whole, rest].join("\n"));
console.log(texts.size, "texts,", without.length, "parts without one");

// Record 0 of the table of names is the copyright line, 9 the designer, 8 the maker, 16 or 1 the family.
const names = (file) => {
  const b = fs.readFileSync(file), found = {};
  const count = b.readUInt16BE(4);
  for (let i = 0; i < count; i++) {
    if (b.toString("latin1", 12 + i * 16, 16 + i * 16) !== "name") continue;
    const at = b.readUInt32BE(20 + i * 16), text = at + b.readUInt16BE(at + 4);
    for (let n = 0; n < b.readUInt16BE(at + 2); n++) {
      const r = at + 6 + n * 12;
      if (b.readUInt16BE(r) !== 3 || b.readUInt16BE(r + 4) !== 0x409) continue;
      const from = text + b.readUInt16BE(r + 10);
      const swapped = Buffer.from(b.subarray(from, from + b.readUInt16BE(r + 8))).swap16();
      found[b.readUInt16BE(r + 6)] = swapped.toString("utf16le");
    }
  }
  return found;
};
const notices = new Map();
for (const file of fs.readdirSync(path.join(here, "fonts")).filter((f) => f.endsWith(".ttf"))) {
  const n = names(path.join(here, "fonts", file));
  const family = n[16] || n[1];
  if (!notices.has(family)) notices.set(family, n[0]);
  if (process.env.SHOW) console.log(family, "|", n[0], "|", n[8], "|", n[9], "|", n[13]);
}
const text = fs.readFileSync(ofl, "utf8").replace(/\r/g, "");
const licence = text.slice(text.indexOf("This Font Software is licensed"));
const head = [...notices].map(([family, line]) => `${family}\n    ${line}`).join("\n");
fs.writeFileSync(path.join(out, "ofl.txt"), `${head}\n\n${licence.trimEnd()}\n`);
fs.appendFileSync(path.join(here, "LICENCES.txt"), `\n${rule}\nThe letters\n${rule}\n\n${head}\n\n${licence.trimEnd()}\n`);
console.log(lines.length, "parts,", notices.size, "families");
