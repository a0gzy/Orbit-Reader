use crate::{
    books::{self, Book},
    dropbox::{self, File, MoonPosition},
    Settings,
};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Dropbox,
    Folder,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dropbox => "Dropbox",
            Self::Folder => "Общая папка",
        }
    }
}

fn book_extension(name: &str) -> Option<String> {
    if !dropbox::filename(name) {
        return None;
    }
    let extension = Path::new(name).extension()?.to_str()?.to_ascii_lowercase();
    matches!(extension.as_str(), "epub" | "fb2" | "txt" | "md").then_some(extension)
}

pub fn list(source: Source, settings: &Settings) -> Result<Vec<File>, String> {
    let files = match source {
        Source::Dropbox => dropbox::connect(&settings.dropbox)?.books()?,
        Source::Folder => {
            let entries = fs::read_dir(&settings.folder)
                .map_err(|e| format!("Не удалось открыть общую папку: {e}"))?;
            entries
                .filter_map(Result::ok)
                .filter_map(|entry| {
                    if !entry.file_type().ok()?.is_file() {
                        return None;
                    }
                    let name = entry.file_name().into_string().ok()?;
                    Some(File {
                        name,
                        size: entry.metadata().ok()?.len(),
                        path_display: String::new(),
                        rev: String::new(),
                        server_modified: String::new(),
                        content_hash: None,
                    })
                })
                .collect()
        }
    };
    let mut supported: Vec<_> = files
        .into_iter()
        .filter(|f| book_extension(&f.name).is_some())
        .collect();
    supported.sort_by(|a, b| orbit_core::catalog::natural(&a.name, &b.name));
    Ok(supported)
}

fn save_book(root: &Path, logical_name: &str, bytes: &[u8]) -> Result<Book, String> {
    let ext = book_extension(logical_name).ok_or("Неподдерживаемый формат книги")?;
    // Books are kept under their own names, so the folder is usable by hand too.
    let folder = root.to_path_buf();
    let path = folder.join(logical_name);
    let mut book = books::import_bytes(&path, logical_name, bytes)?;
    let _ = ext;
    fs::create_dir_all(&folder).map_err(|e| format!("Папка книг недоступна: {e}"))?;
    if !path.exists() {
        let staging = folder.join(format!("{}.tmp", rand::random::<u64>()));
        let result = (|| -> std::io::Result<()> {
            let mut f = OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&staging)?;
            f.write_all(bytes)?;
            f.sync_all()?;
            drop(f);
            fs::rename(&staging, &path)
        })();
        if let Err(error) = result {
            let _ = fs::remove_file(staging);
            return Err(format!("Не удалось сохранить книгу: {error}"));
        }
    } else if books::digest(&books::source_bytes(&path)?) != book.id {
        return Err("В папке книг уже есть другой файл с таким именем. Переименуйте его или выберите другую папку книг.".into());
    }
    book.source = Some(
        path.canonicalize()
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned(),
    );
    Ok(book)
}

pub struct Download {
    pub books: Vec<Book>,
    pub positions: Vec<MoonPosition>,
    pub errors: Vec<String>,
}

pub fn download(
    source: Source,
    settings: &Settings,
    selected: Vec<File>,
    root: &Path,
    seen: &BTreeMap<String, String>,
) -> Result<Download, String> {
    let dbx = if source == Source::Dropbox {
        Some(dropbox::connect(&settings.dropbox)?)
    } else {
        None
    };
    let mut result = Download {
        books: Vec::new(),
        positions: Vec::new(),
        errors: Vec::new(),
    };
    for entry in selected {
        let get = || -> Result<Book, String> {
            if book_extension(&entry.name).is_none() {
                return Err("Неподдерживаемый формат книги".into());
            }
            let bytes = match &dbx {
                Some(dbx) => dbx.download_book(&entry)?,
                None => books::source_bytes(&Path::new(&settings.folder).join(&entry.name))?,
            };
            save_book(root, &entry.name, &bytes)
        };
        match get() {
            Ok(b) => result.books.push(b),
            Err(e) => result.errors.push(format!("{} · {e}", entry.name)),
        }
    }
    if let Some(dbx) = &dbx {
        let names = result
            .books
            .iter()
            .filter_map(|b| {
                Some((
                    b.filename.as_ref()?.to_lowercase(),
                    crate::moon::BookVersion::new(b, crate::text_revision(b), None),
                ))
            })
            .collect();
        match dbx.moon_positions(&names, seen) {
            Ok(positions) => result.positions = positions,
            Err(e) => result.errors.push(format!("Позиции Moon+ Reader · {e}")),
        }
    }
    Ok(result)
}

pub struct Upload {
    pub id: String,
    pub name: String,
    pub source: PathBuf,
}

pub fn upload(
    config: &dropbox::Config,
    books: Vec<Upload>,
) -> Result<Vec<(String, String, Result<(), String>)>, String> {
    let dbx = dropbox::connect(config)?;
    let mut results = Vec::new();
    for book in books {
        let send = || -> Result<(), String> {
            let bytes = books::source_bytes(&book.source)?;
            if books::digest(&bytes) != book.id {
                return Err(
                    "Исходный файл изменился после импорта. Добавьте актуальный файл в библиотеку."
                        .into(),
                );
            }
            dbx.upload_book(&book.name, bytes)
        };
        results.push((book.id.clone(), book.name.clone(), send()));
    }
    Ok(results)
}
