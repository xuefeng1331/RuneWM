//! The settings as they are written: the file, the ones it includes, and `$words` that stand for something else.

use std::path::{Path, PathBuf};

/// One `key = value`.
#[derive(Debug, PartialEq)]
pub struct Line {
    /// the how manieth line it is, all files counted together
    pub n: usize,
    /// for messages, such as `line 3` or `colours.conf, line 3`
    pub at: String,
    pub key: String,
    pub value: String,
    /// whether it is in the file itself, not in an included one
    pub own: bool,
}

#[derive(Debug, Default, PartialEq)]
pub struct Source {
    pub lines: Vec<Line>,
    pub words: Vec<(String, String)>,
    /// every included file, also those that aren't there yet
    pub files: Vec<PathBuf>,
    pub wrong: Vec<(usize, String)>,
    count: usize,
}

/// so deep can one file include another
const DEEP: usize = 10;
const LONGEST: u64 = 1 << 20;

pub fn read(text: &str, dir: &Path) -> Source {
    let mut source = Source::default();
    source.take(text, dir, &[]);
    source
}

/// Where a file is that is named in the settings: beside them, unless it says where.
pub fn path(name: &str, dir: &Path) -> PathBuf {
    match name.strip_prefix("~/") {
        Some(rest) => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(rest),
        None => dir.join(name),
    }
}

impl Source {
    fn take(&mut self, text: &str, dir: &Path, inside: &[PathBuf]) {
        for (i, line) in text.lines().enumerate() {
            self.count += 1;
            let (n, line) = (self.count, line.trim());
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = match inside.last() {
                Some(file) => format!("{}, line {}", file.file_name().unwrap_or_default().to_string_lossy(), i + 1),
                None => format!("line {}", i + 1),
            };
            let Some((key, value)) = line.split_once('=').map(|(k, v)| (k.trim(), v.trim())) else {
                self.wrong.push((n, format!("{at}: no '=' in {line:?}")));
                continue;
            };
            if key == "include" {
                if let Err(why) = self.include(value, dir, inside) {
                    self.wrong.push((n, format!("{at}: {why}")));
                }
            } else if let Some(word) = key.strip_prefix('$') {
                if word.is_empty() || !word.chars().all(is_word) {
                    self.wrong.push((n, format!("{at}: a word is made of letters, digits and _, not {key:?}")));
                    continue;
                }
                self.words.retain(|(w, _)| w != word);
                self.words.push((word.into(), value.into()));
            } else {
                self.lines.push(Line { n, at, key: key.into(), value: value.into(), own: inside.is_empty() });
            }
        }
    }

    /// A file, or everything in a folder that ends in `.conf`, by name.
    fn include(&mut self, name: &str, dir: &Path, inside: &[PathBuf]) -> Result<(), String> {
        if name.is_empty() {
            return Err("include needs the name of a file".into());
        }
        let path = path(name, dir);
        let mut files = vec![path.clone()];
        if path.is_dir() {
            files = std::fs::read_dir(&path).map_err(|err| format!("{}: {err}", path.display()))?.flatten()
                .map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "conf")).collect();
            files.sort();
            // a new one may come
            self.files.push(path.join(".conf"));
        }
        for file in files {
            let real = std::fs::canonicalize(&file).unwrap_or_else(|_| file.clone());
            self.files.extend((real != file).then(|| real.clone()));
            self.files.push(file.clone());
            if inside.contains(&real) {
                return Err(format!("{} includes itself", file.display()));
            }
            if inside.len() >= DEEP {
                return Err(format!("{}: more than {DEEP} files inside each other", file.display()));
            }
            let text = load(&real).map_err(|why| format!("{}: {why}", file.display()))?;
            let folder = file.parent().unwrap_or(dir).to_path_buf();
            self.take(&text, &folder, &[inside, &[real]].concat());
        }
        Ok(())
    }
}

/// What is in a file, if it is one, and not a huge one.
pub fn load(file: &Path) -> Result<String, String> {
    match std::fs::metadata(file) {
        Ok(what) if !what.is_file() => Err("not a file".into()),
        Ok(what) if what.len() > LONGEST => Err("too long".into()),
        Ok(_) => std::fs::read(file).map(|text| String::from_utf8_lossy(&text).into_owned()).map_err(|err| err.to_string()),
        Err(err) => Err(err.to_string()),
    }
}

/// Writes a file in one go, so nobody ever sees half of it. A link stays one, and it stays as secret as it was.
pub fn save(file: &Path, text: &str) -> std::io::Result<()> {
    let real = file.canonicalize().unwrap_or(file.into());
    let mut new = real.clone().into_os_string();
    new.push(".new~");
    std::fs::write(&new, "")?;
    if let Ok(old) = std::fs::metadata(&real) {
        std::fs::set_permissions(&new, old.permissions())?;
    }
    std::fs::write(&new, text)?;
    std::fs::rename(&new, &real)
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// `text` with every `$word` replaced that is known; the others may mean something to a shell.
pub fn expand(text: &str, words: &[(String, String)]) -> String {
    let mut text = text.to_string();
    // a word can stand for words
    for _ in 0..DEEP {
        let mut new = String::new();
        let mut rest = text.as_str();
        while let Some((before, after)) = rest.split_once('$') {
            let word = &after[..after.find(|c| !is_word(c)).unwrap_or(after.len())];
            new += before;
            match words.iter().find(|(w, _)| w == word) {
                Some((_, value)) => new += value,
                None => new = new + "$" + word,
            }
            rest = &after[word.len()..];
        }
        new += rest;
        if new == text || new.len() > 65_536 {
            break;
        }
        text = new;
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words() {
        let words = read("$pink = ff9ec4\n$accent = #$pink\n$loop = $loop$loop\n$pink = ffaacc", Path::new("/")).words;
        assert_eq!(expand("$accent and $pink, $pinker $HOME $1 5$", &words), "#ffaacc and ffaacc, $pinker $HOME $1 5$");
        assert!(expand("$loop", &words).len() < 100_000);
        assert_eq!(read("$a-b = 1\n$ = 2", Path::new("/")).wrong.len(), 2);
    }

    #[test]
    fn files_in_files() {
        let dir = std::env::temp_dir().join(format!("runewm-source-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("parts")).unwrap();
        let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
        write("a.conf", "gaps = 1\ninclude = parts/x.conf\nnonsense\n");
        write("parts/x.conf", "gaps = 2\ninclude = y.conf");
        write("parts/y.conf", "gaps = 3\n$w = 1");
        write("parts/readme", "gaps = 99");
        write("loop.conf", "include = loop.conf\nborder = 1");
        let got = read("gaps = 0\ninclude = a.conf\ngaps = 4", &dir);
        assert_eq!(got.lines.iter().map(|l| l.value.as_str()).collect::<Vec<_>>(), ["0", "1", "2", "3", "4"]);
        assert_eq!(got.lines.iter().map(|l| l.own).collect::<Vec<_>>(), [true, false, false, false, true]);
        assert_eq!((got.wrong.len(), got.lines[3].at.as_str(), got.words.len()), (1, "y.conf, line 1", 1));
        assert!(got.wrong[0].1.starts_with("a.conf, line 3: "), "{:?}", got.wrong);
        // a folder: by name, and only what ends in .conf
        assert_eq!(read("include = parts", &dir).lines.iter().map(|l| l.value.as_str()).collect::<Vec<_>>(), ["2", "3", "3"]);
        let looped = read("include = loop.conf", &dir);
        assert_eq!((looped.lines.len(), looped.wrong.len()), (1, 1), "{looped:?}");
        // one that isn't there yet is still worth watching
        let missing = read("include = later.conf\ninclude = /dev/zero\ninclude =", &dir);
        assert_eq!((missing.wrong.len(), missing.files[0].clone()), (3, dir.join("later.conf")));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
