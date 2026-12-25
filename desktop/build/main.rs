//! Puts into the program what it carries inside: every font of `fonts/`, every table of words of `../text/<language>/`,
//! the icon. A new file or a new language is enough, no list has to be changed.
mod icon;

use std::{
    env,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// Files of a folder with one of these endings, in a fixed order.
fn files(folder: &Path, endings: &[&str]) -> Vec<PathBuf> {
    println!("cargo:rerun-if-changed={}", folder.display());
    let ending = |path: &PathBuf| path.extension().is_some_and(|e| endings.iter().any(|x| e.eq_ignore_ascii_case(x)));
    let mut all: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(ending).collect();
    all.sort();
    all
}

/// The tables of all languages as (language, name of the file, JSON), and the words that are the same for all of them.
fn words(folder: &Path) -> String {
    println!("cargo:rerun-if-changed={}", folder.display());
    let mut languages: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
    // Beside them lies what tests and tools read.
    languages.retain(|path| path.is_dir() && path.file_name().is_some_and(|name| name != "tests"));
    languages.sort();
    let mut code = "pub static WORDS: &[(&str, &str, &str)] = &[\n".to_owned();
    for language in languages {
        let name = language.file_name().unwrap_or_default().to_string_lossy();
        for file in files(&language, &["json"]) {
            println!("cargo:rerun-if-changed={}", file.display());
            let stem = file.file_stem().unwrap_or_default().to_string_lossy();
            let _ = writeln!(code, "    ({name:?}, {stem:?}, include_str!({:?})),", file.display().to_string());
        }
    }
    let books = folder.join("books.json");
    println!("cargo:rerun-if-changed={}", books.display());
    let _ = writeln!(code, "];\npub static BOOK_WORDS: &str = include_str!({:?});", books.display().to_string());
    code
}

fn table(name: &str, kind: &str, include: &str, files: &[PathBuf]) -> String {
    let mut code = format!("pub static {name}: &[(&str, {kind})] = &[\n");
    for file in files {
        println!("cargo:rerun-if-changed={}", file.display());
        let stem = file.file_stem().unwrap_or_default().to_string_lossy();
        let _ = writeln!(code, "    ({stem:?}, {include}!({:?})),", file.display().to_string());
    }
    code + "];\n"
}

fn main() {
    let here = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    println!("cargo:rerun-if-changed=build");
    // By these the clouds know the program. It takes them out of the environment while it is compiled (`cloud/mod.rs`), and is compiled anew when
    // one of them is another.
    ["DROPBOX_APP_KEY", "GOOGLE_CLIENT_ID", "GOOGLE_CLIENT_SECRET"].iter().for_each(|key| println!("cargo:rerun-if-env-changed={key}"));
    let fonts = table("FONTS", "&[u8]", "include_bytes", &files(&here.join("fonts"), &["ttf", "otf"]));
    fs::write(out.join("carried.rs"), fonts + &words(&here.parent().unwrap_or(&here).join("text"))).expect("write carried.rs");
    resource(&out);
    linker(&out);
}

/// What Windows tells about the file, beside its version.
const FACTS: [(&str, &str); 3] =
    [("FileDescription", "Orbit Reader"), ("ProductName", "Orbit Reader"), ("OriginalFilename", "Orbit Reader.exe")];

/// The icon, which gpui gives to the window and Explorer shows, and what Windows tells about the file: name and version. Without a compiler
/// for resources the program is built all the same, and says so.
fn resource(out: &Path) {
    fs::write(out.join("orbit.ico"), icon::ico()).expect("write the icon");
    let microsoft = env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    if let Err(why) = if microsoft { with_rc(out) } else { with_windres(out) } {
        println!("cargo:warning=no icon and no version in the program: {why}");
    }
}

/// With rc.exe of the Windows SDK, which stands beside every linker of Microsoft: so GitHub builds the program for everybody.
fn with_rc(out: &Path) -> Result<(), String> {
    // rc.exe is asked for by its place in the registry, or by RC_PATH.
    let mut resource = winresource::WindowsResource::new();
    let icon = out.join("orbit.ico");
    resource.set_icon(icon.to_str().ok_or("the folder of the build has a name that is no text")?);
    FACTS.iter().for_each(|(name, value)| _ = resource.set(name, value));
    resource.compile_for(&env::var("CARGO_PKG_NAME").expect("name")).map_err(|error| format!("rc.exe: {error}"))
}

/// With windres of the GNU tools.
fn with_windres(out: &Path) -> Result<(), String> {
    let version = env::var("CARGO_PKG_VERSION").expect("version");
    let mut numbers: Vec<&str> = version.split(['.', '-', '+']).take(3).collect();
    numbers.push("0");
    let numbers = numbers.join(",");
    let words = FACTS.into_iter().chain([("FileVersion", version.as_str()), ("ProductVersion", version.as_str())]);
    let words: String = words.map(|(name, value)| format!("VALUE \"{name}\", \"{value}\"\n")).collect();
    let script = format!(
        "1 ICON \"orbit.ico\"\n1 VERSIONINFO\nFILEVERSION {numbers}\nPRODUCTVERSION {numbers}\nFILEOS 0x40004\nFILETYPE 0x1\n{{\n\
         BLOCK \"StringFileInfo\" {{\nBLOCK \"000004b0\" {{\n{words}}}\n}}\n\
         BLOCK \"VarFileInfo\" {{\nVALUE \"Translation\", 0x0, 0x04b0\n}}\n}}\n"
    );
    fs::write(out.join("orbit.rc"), script).expect("write the resource script");
    // Inside OUT_DIR with plain names: the preprocessor of windres breaks on spaces.
    let made = Command::new("windres").current_dir(out).args(["orbit.rc", "-O", "coff", "-o", "orbit-res.o"]).status();
    match made {
        Ok(status) if status.success() => {
            println!("cargo:rustc-link-arg-bins={}", out.join("orbit-res.o").display());
            Ok(())
        }
        other => Err(format!("windres: {other:?}")),
    }
}

/// The linker of the Rust toolchain takes a fifth of the time of GNU ld. It is asked only for this program: a flag for
/// everything would make cargo compile gpui anew. With ORBIT_GNU_LD in the environment all stays with GNU.
fn linker(out: &Path) {
    println!("cargo:rerun-if-env-changed=ORBIT_GNU_LD");
    if env::var_os("ORBIT_GNU_LD").is_some() || !env::var("TARGET").is_ok_and(|target| target.ends_with("windows-gnu")) {
        return;
    }
    let rustc = env::var_os("RUSTC").unwrap_or("rustc".into());
    let folder = Command::new(&rustc).args(["--print", "sysroot"]).output();
    let folder = folder.map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned()).unwrap_or_default();
    let lld = Path::new(&folder).join("lib/rustlib").join(env::var("TARGET").unwrap_or_default()).join("bin/gcc-ld/ld.lld.exe");
    let between = out.join("ld.lld.exe");
    let made = Command::new(&rustc)
        .args(["build/ld.rs", "--edition=2024", "-Copt-level=1", "-Cstrip=symbols", "-Clinker=gcc", "-o"])
        .arg(&between)
        .env("ORBIT_LLD", &lld)
        .status();
    if lld.is_file() && made.is_ok_and(|status| status.success()) {
        println!("cargo:rustc-link-arg-bins=-fuse-ld=lld");
        println!("cargo:rustc-link-arg-bins=-B{}", out.display().to_string().replace('\\', "/"));
    } else {
        println!("cargo:warning=the program is linked with GNU ld, which is slower");
    }
}
