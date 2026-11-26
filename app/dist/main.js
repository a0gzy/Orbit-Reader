import { pageCount, pageText, restoredPage, withPage } from './reader.mjs';
const $ = id => document.getElementById(id);
let db, active, saving = false;
const message = text => { $('status').textContent = text; };
function store(mode, action) {
  return new Promise((resolve, reject) => {
    const transaction = db.transaction('books', mode);
    const request = action(transaction.objectStore('books'));
    transaction.oncomplete = () => resolve(request.result);
    transaction.onerror = () => reject(transaction.error);
    transaction.onabort = () => reject(transaction.error);
  });
}
async function library() {
  const books = await store('readonly', s => s.getAll());
  $('books').replaceChildren();
  if (!books.length) $('books').textContent = 'Добавьте первую книгу — она останется доступной без интернета.';
  for (const book of books) {
    const button = document.createElement('button');
    button.className = 'book';
    button.textContent = book.title;
    const info = document.createElement('small');
    info.textContent = `Страница ${restoredPage(book) + 1} из ${pageCount(book.text)}`;
    button.append(info);
    button.onclick = () => { active = book; render(); $('title').focus(); };
    $('books').append(button);
  }
}
function render() {
  $('library').hidden = true; $('reader').hidden = false;
  active.page = restoredPage(active);
  $('title').textContent = active.title;
  $('page').textContent = pageText(active.text, active.page);
  $('position').textContent = `${active.page + 1} / ${pageCount(active.text)}`;
  $('previous').disabled = active.page === 0;
  $('next').disabled = active.page + 1 >= pageCount(active.text);
}
async function turn(delta) {
  if (saving) return;
  saving = true;
  $('previous').disabled = true; $('next').disabled = true; $('back').disabled = true;
  const next = withPage(active, active.page + delta);
  try { await store('readwrite', s => s.put(next)); active = next; render(); $('page').focus(); message('Позиция сохранена на устройстве.'); }
  catch { message('Не удалось сохранить позицию. Проверьте свободное место.'); }
  finally { saving = false; $('back').disabled = false; render(); }
}
$('previous').onclick = () => turn(-1);
$('next').onclick = () => turn(1);
$('back').onclick = async () => {
  $('reader').hidden = true; $('library').hidden = false;
  try { await library(); $('library-title').focus(); }
  catch { message('Не удалось открыть библиотеку. Перезапустите приложение.'); }
};
$('size').oninput = () => { $('page').style.fontSize = `${$('size').value}px`; $('size-value').value = $('size').value; };
$('file').onchange = async event => {
  const file = event.target.files[0];
  if (!file) return;
  $('file').disabled = true; message('Открываю книгу…');
  try {
    if (!/\.(txt|md)$/i.test(file.name)) throw Error('Выберите TXT или Markdown.');
    if (file.size > 10 * 1024 * 1024) throw Error('Максимальный размер — 10 МБ.');
    const bytes = await file.arrayBuffer();
    const text = new TextDecoder('utf-8', { fatal: true }).decode(bytes);
    if (!text.trim()) throw Error('В книге нет текста.');
    const id = Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', bytes)), b => b.toString(16).padStart(2, '0')).join('');
    const existing = await store('readonly', s => s.get(id));
    const book = existing || withPage({ id, title: file.name.replace(/\.(txt|md)$/i, ''), text }, 0);
    await store('readwrite', s => s.put(book));
    active = book; render(); $('title').focus(); message('Книга сохранена на этом устройстве.');
  } catch (error) { message(error instanceof TypeError ? 'Нужен TXT/Markdown в UTF-8 и браузер с HTTPS.' : error.message || 'Не удалось сохранить книгу. Проверьте свободное место.'); }
  finally { $('file').value = ''; $('file').disabled = !db; }
};
async function start() {
  $('file').disabled = true;
  try {
    db = await new Promise((resolve, reject) => {
      const request = indexedDB.open('orbit-mobile-v1', 1);
      request.onupgradeneeded = () => request.result.createObjectStore('books', { keyPath: 'id' });
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
      request.onblocked = () => reject(Error('Закройте другие вкладки Orbit Reader.'));
    });
    await library(); $('file').disabled = false;
  } catch { message('Хранилище недоступно. Откройте приложение в обычной вкладке и разрешите хранение данных.'); }
  if ('serviceWorker' in navigator && window.isSecureContext) {
    try { await navigator.serviceWorker.register('./sw.js'); }
    catch { message('Офлайн-режим недоступен. Пока не закрывайте вкладку без интернета.'); }
  }
}
start();
