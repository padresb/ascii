//! Plain text is authoritative. A companion record keeps colors only while it
//! matches the text, so editing a file outside the app cannot shift colors.
use std::{fs, io::{self, Read, Write}, path::{Path, PathBuf}};
use crate::grid::{Grid, CELLS, INKS};

fn invalid() -> io::Error { io::Error::new(io::ErrorKind::InvalidData, "Invalid drawing") }

fn read(path: &Path) -> io::Result<String> {
    let mut text = String::new();
    fs::File::open(path)?.take(4097).read_to_string(&mut text)?;
    if text.len() > 4096 { return Err(invalid()); }
    Ok(text)
}

fn record(grid: &Grid, sequence: u64) -> String {
    let colors: String = grid.0.iter().map(|c| (b'0' + c.ink) as char).collect();
    format!("ascii-1 {sequence}\n{colors}\n{}END\n", grid.text())
}

fn decode(data: &str) -> Option<(u64, Grid)> {
    let (header, body) = data.strip_suffix("END\n")?.split_once('\n')?;
    let sequence = header.strip_prefix("ascii-1 ")?.parse().ok()?;
    let (colors, text) = body.split_once('\n')?;
    let mut grid = Grid::parse(text)?;
    if grid.text() != text || colors.len() != CELLS { return None; }
    for (c, byte) in grid.0.iter_mut().zip(colors.bytes()) {
        c.ink = byte.checked_sub(b'0')?;
        if c.ink as usize >= INKS.len() || (c.glyph == ' ' && c.ink != 0) { return None; }
    }
    Some((sequence, grid))
}

pub struct Store {
    root: PathBuf,
    prefix: &'static str,
    sequence: u64,
}

impl Store {
    pub fn open(data: &Path) -> (Self, Grid) {
        let directory = data.join("ascii");
        let (root, prefix) = if fs::create_dir_all(&directory).is_ok() {
            (directory, "")
        } else {
            // Older runtimes allow only /data/NAME.* files, each at most 4 KiB.
            (data.to_owned(), "ascii.")
        };
        let mut store = Self { root, prefix, sequence: 0 };
        let (sequence, grid) = ["a", "b"].into_iter()
            .filter_map(|slot| decode(&read(&store.path(slot)).ok()?))
            .max_by_key(|(seq, _)| *seq).unwrap_or_default();
        store.sequence = sequence;
        (store, grid)
    }

    fn path(&self, name: &str) -> PathBuf { self.root.join(format!("{}{name}", self.prefix)) }

    pub fn autosave(&mut self, grid: &Grid) -> io::Result<()> {
        let next = self.sequence.checked_add(1).ok_or_else(invalid)?;
        let slot = if next % 2 == 0 { "a" } else { "b" };
        fs::write(self.path(slot), record(grid, next))?;
        self.sequence = next;
        Ok(())
    }

    pub fn files(&self) -> io::Result<Vec<String>> {
        let mut names = Vec::new();
        for item in fs::read_dir(&self.root)? {
            let item = item?;
            let Some(name) = item.file_name().to_str().map(str::to_owned) else { continue };
            if let Some(name) = name.strip_prefix(self.prefix) {
                if name.ends_with(".txt") && item.file_type()?.is_file() {
                    names.push(name.to_owned());
                }
            }
        }
        names.sort_unstable_by(|a,b| b.cmp(a));
        Ok(names)
    }

    pub fn load(&self, name: &str) -> io::Result<Grid> {
        if !name.ends_with(".txt") || name.contains('/') { return Err(invalid()); }
        let path = self.path(name);
        let text = read(&path)?;
        let grid = Grid::parse(&text).ok_or_else(invalid)?;
        if let Some((_, colored)) = read(&path.with_extension("ink")).ok().and_then(|s| decode(&s)) {
            if colored.text() == grid.text() { return Ok(colored); }
        }
        Ok(grid)
    }

    /// New names only. A failure while writing either part rolls back only the
    /// files created by this save. Earlier snapshots and both drafts stay intact.
    pub fn save(&self, grid: &Grid, export: bool) -> io::Result<String> {
        let content = if export { grid.ansi() } else { grid.text() };
        let ext = if export { "ans" } else { "txt" };
        for i in 1..=9999 {
            let name = format!("{i:04}.{ext}");
            let path = self.path(&name);
            let mut out = match fs::File::create_new(&path) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                result => result?,
            };
            // Explicit saves should surface a storage service write-back error
            // before we report success or replace the active drawing.
            let result = out.write_all(content.as_bytes()).and_then(|()| out.sync_all());
            drop(out);
            if let Err(e) = result {
                let _ = fs::remove_file(&path);
                return Err(e);
            }
            if !export {
                let sidecar = path.with_extension("ink");
                let mut ink = match fs::File::create_new(&sidecar) {
                    Ok(file) => file,
                    Err(e) => {
                        fs::remove_file(&path)?;
                        if e.kind() == io::ErrorKind::AlreadyExists { continue; }
                        return Err(e);
                    }
                };
                let result = ink.write_all(record(grid, 0).as_bytes()).and_then(|()| ink.sync_all());
                if let Err(e) = result {
                    drop(ink);
                    let _ = fs::remove_file(sidecar);
                    let _ = fs::remove_file(&path);
                    return Err(e);
                }
            }
            return Ok(path.display().to_string());
        }
        Err(io::Error::new(io::ErrorKind::AlreadyExists, "No free name"))
    }
}
