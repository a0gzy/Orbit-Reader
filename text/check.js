// node text/check.js [--all]: compares every language with the Russian tables, which are always whole. Errors end with code 1. With --all, for a
// release, a gap is an error too, and so is a language of FORMS that is not there. places.json says where little room is and what may differ.
// Needs Node 18.17 or later and nothing else.
const fs = require("fs"), path = require("path"), here = __dirname, release = process.argv.includes("--all");
const json = (...file) => JSON.parse(fs.readFileSync(path.join(here, ...file), "utf8")), places = json("places.json");
const FORMS = { ru: 3, en: 2, de: 2, es: 2, fr: 2, pt: 2, zh: 1 }, holes = (text) => [...new Set(text.match(/\{[a-z]+\}/g))];
const WRONG = { ru: /["„]/, en: /["„«»]/, es: /["„]/, de: /["«»”]/, pt: /["„«»]/, zh: /["„«»]|[\u4e00-\u9fff][,;:?!]/, fr: /["„“”]|[^~\d][:;!?»%](?![\/\d])|«[^~]/ };
let errors = 0;
const say = (bad, ...words) => { errors += bad; console.log(bad ? "ERROR" : "look ", ...words); };
// The codes of the core have names like keys of other files, "cloud.busy": they are told apart by the name of theirs.
const read = (language) => Object.assign({}, ...fs.readdirSync(path.join(here, language)).filter((file) => file.endsWith(".json")).map((file) => {
  const table = json(language, file);
  if (file === "core.json") return Object.fromEntries(Object.entries(table).map(([key, value]) => ["core." + key, value]));
  for (const key in table) if (!key.startsWith(file.replace("json", ""))) say(1, language, key, "lies in the wrong file");
  return table;
}));
// Width of a line in the letters of the program: cmap format 4 and hmtx of a carried font. A sign that it lacks (Chinese) is as wide as high.
const font = (file) => {
  const b = fs.readFileSync(path.join(here, places.fonts, file)), at = {}, u = (o) => b.readUInt16BE(o), known = new Map();
  for (let i = 0; i < u(4); i++) at[b.toString("latin1", 12 + i * 16, 16 + i * 16)] = b.readUInt32BE(20 + i * 16);
  for (let i = 0; i < u(at.cmap + 2); i++) {
    const s = at.cmap + b.readUInt32BE(at.cmap + 8 + i * 8), n = u(s) === 4 ? u(s + 6) / 2 : 0;
    for (let k = 0; k < n; k++) {
      const [end, start, delta, range] = [14, 16 + n * 2, 16 + n * 4, 16 + n * 6].map((o) => s + o + k * 2);
      for (let c = u(start); c <= u(end) && c < 0xffff; c++) known.set(c, u(range) ? u(range + u(range) + (c - u(start)) * 2) : (c + u(delta)) & 0xffff);
    }
  }
  const em = u(at.head + 18), last = u(at.hhea + 34) - 1, one = (glyph) => (glyph ? u(at.hmtx + 4 * Math.min(glyph, last)) / em : 1);
  return (text) => [...text].reduce((sum, c) => sum + one(known.get(c.codePointAt(0))), 0);
};
const fonts = {}, parts = (value) => (Array.isArray(value) ? value : value.split("|")), ru = read("ru");
// What stands in a hole: a sample, or with "@" the words of a key in this language.
const filled = (text, table) => text.replace(/\{([a-z]+)\}/g, (_, name) => {
  const sample = places.samples[name] ?? "88";
  return sample.startsWith("@") ? parts(table[sample.slice(1)] ?? ru[sample.slice(1)])[0] : sample;
}).replace(/\*/g, "").replace(/~/g, " ");
const wide = (words, table, weight = "SemiBold") => Math.max(...words.map((text) => (fonts[weight] ??= font(`SofiaSans-${weight}.ttf`))(filled(text, table))));

const files = (folder) => fs.existsSync(folder) ? fs.readdirSync(folder, { recursive: true }).map((name) => path.join(folder, name)) : [];
const code = places.sources.flatMap((folder) => files(path.join(here, folder))).filter((name) => /\.(rs|kt)$/.test(name)).map((name) => fs.readFileSync(name, "utf8")).join("\n");
for (const key of [...Object.keys(ru), ...Object.keys(json("books.json"))]) if (!code.includes(`"${key.replace(/^core\./, "")}"`)) say(1, "ru", key, "is shown by nobody");
for (const [language, forms] of Object.entries(FORMS)) {
  if (!fs.existsSync(path.join(here, language))) { say(+release, language, "is not there"); continue; }
  const table = language === "ru" ? ru : read(language), gaps = Object.keys(ru).filter((key) => !(key in table));
  if (gaps.length) say(+release, language, gaps.length, "missing:", ...gaps.slice(0, 8));
  for (const key in table) {
    if (!(key in ru)) { say(1, language, key, "is not in the Russian tables"); continue; }
    const own = parts(table[key]), source = parts(ru[key]), free = places.optional[key] ?? [], same = language === "ru" || places.same.includes(key);
    const needs = Array.isArray(ru[key]) ? source.length : source.length > 1 && !(own.length === 1 && free.includes("n")) ? forms : 1;
    if (own.length !== needs || Array.isArray(ru[key]) !== Array.isArray(table[key])) say(1, language, key, "has", own.length, "parts, needs", needs);
    for (const text of own) {
      const odd = [...holes(text).filter((hole) => !holes(source[0]).includes(hole)), ...holes(source[0]).filter((hole) => !text.includes(hole) && !free.includes(hole.slice(1, -1)))];
      if (odd.length) say(1, language, key, "placeholders", ...odd, "in:", text);
      if (WRONG[language].test(text) || !same && /[А-яЁё]/.test(text)) say(1, language, key, "has signs of another language:", text);
      if (/^ | $|  |\.\.\.|['\u00a0\u202f]/.test(text) || text.split("*").length % 2 === 0) say(1, language, key, "has wrong spaces, dots, apostrophes or stars:", text);
    }
    if (!same && own.join() === source.join() && /\p{L}{3}/u.test(own[0].replace(/\{[a-z]+\}/g, ""))) say(0, language, key, "is not translated:", own[0]);
    const [room, size, weight] = places.room[key] ?? [], long = wide(own, table, weight), before = wide(source, ru);
    if (room && long * size > room) say(1, language, key, "takes", Math.ceil(long * size), "px, has", room);
    if (!room && before < 20 && long > 4 && long > before * 1.5) say(0, language, key, "is", (long / before).toFixed(1), "times as long as in Russian:", own[0]);
  }
  // Rows that do not wrap: what is always there, and one after the other the widest of some words.
  for (const [name, { room, fixed, words }] of Object.entries(places.rows)) {
    if (words.some(([keys]) => [keys].flat().some((key) => !(key in table)))) continue;
    const long = words.reduce((sum, [keys, size, weight]) => sum + size * Math.max(...[keys].flat().map((key) => wide(parts(table[key]), table, weight))), fixed);
    if (long > room) say(1, language, `the row "${name}" takes`, Math.ceil(long), "px, has", room);
    else if (process.argv.includes("--rows")) console.log("     ", language, name, Math.ceil(long), "of", room);
  }
}
console.log(errors ? `${errors} errors` : "all tables are whole");
process.exitCode = +(errors > 0);
