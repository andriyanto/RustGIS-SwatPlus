//! A run of the engine's WebAssembly module, `swat_wasm.wasm`, as the browser makes it (decision
//! K11: loaded and run beside the app, never linked into it). The module takes the project as a
//! tar archive of its TxtInOut files and gives back a tar archive of the tables and `run.json`
//! (swatplus-rust's `docs/runner.md`); the page runs it in a Web Worker, so the app keeps
//! drawing, and stops it by ending the worker. This module makes the input archive and reads the
//! output one; the page's script does the rest.
//!
//! The module is the pinned release's ([`crate::RELEASE`]), published beside the web app at
//! [`MODULE`] with the release's licence and notice, and checked against [`MODULE_SHA256`]
//! before it runs.

use serde_json::Value;

/// Where the web app publishes the module, from the page's address.
pub const MODULE: &str = "swat/swat_wasm.wasm";

/// The SHA-256 of the pinned release's `swat_wasm.wasm` (inside `swat-wasm-v1.2.0.tar.gz`, whose
/// own SHA-256 the release publishes). Moved with [`crate::RELEASE`].
pub const MODULE_SHA256: &str = "690179906759107f46b9bc8498576da79f1ad94b3ed76068f2aebbd530290026";

/// The module's `flags`: 1 Parquet tables, 2 text tables, 4 SWAT+'s bugs corrected (`--fix-swat`).
pub fn flags(parquet: bool, text: bool, fixes: bool) -> u32 {
    u32::from(parquet) | (u32::from(text) << 1) | (u32::from(fixes) << 2)
}

/// The longest name a file of the input archive may have (the tar header's own field).
const MAX_NAME: usize = 100;

/// A tar archive of `files` (no folder), for the module.
pub fn input_tar(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let size: usize = files.iter().map(|(_, b)| 512 + b.len().div_ceil(512) * 512).sum();
    let mut out = Vec::with_capacity(size + 1024);
    for (name, bytes) in files {
        if name.is_empty() || name.len() > MAX_NAME {
            return Err(format!("{name}: a file name for the engine is 1 to {MAX_NAME} bytes long"));
        }
        let mut h = [0u8; 512];
        h[..name.len()].copy_from_slice(name.as_bytes());
        h[100..108].copy_from_slice(b"0000644\0");
        h[108..116].copy_from_slice(b"0000000\0");
        h[116..124].copy_from_slice(b"0000000\0");
        let len = bytes.len() as u64;
        if len >= 8 << 30 {
            return Err(format!("{name}: larger than a tar archive's entry holds"));
        }
        h[124..136].copy_from_slice(format!("{len:011o}\0").as_bytes());
        h[136..148].copy_from_slice(b"00000000000\0");
        h[156] = b'0';
        h[257..263].copy_from_slice(b"ustar\0");
        h[263..265].copy_from_slice(b"00");
        // The checksum is summed with its own field as spaces.
        h[148..156].copy_from_slice(b"        ");
        let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
        h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        out.extend_from_slice(&h);
        out.extend_from_slice(bytes);
        out.resize(out.len().div_ceil(512) * 512, 0);
    }
    out.resize(out.len() + 1024, 0);
    Ok(out)
}

/// The files of a tar archive: each regular file's name and where its bytes are in `tar`.
/// Folders are left out, and a folder the files share is kept in their names.
pub fn index(tar: &[u8]) -> Result<Vec<(String, std::ops::Range<usize>)>, String> {
    let mut files = Vec::new();
    let mut at = 0usize;
    // A GNU long name ('L') or a pax header's path ('x') names the entry after it.
    let mut next_name: Option<String> = None;
    while at + 512 <= tar.len() {
        let h = &tar[at..at + 512];
        if h.iter().all(|&b| b == 0) {
            break;
        }
        let size = entry_size(h).ok_or_else(|| format!("the archive's entry at byte {at} has no readable size"))?;
        let start = at + 512;
        let end = start.checked_add(size).filter(|&e| e <= tar.len()).ok_or("the archive ends inside an entry")?;
        let data = &tar[start..end];
        match h[156] {
            b'L' => next_name = Some(text(data)),
            b'x' => next_name = pax_path(data).or(next_name),
            b'0' | 0 => {
                let name = next_name.take().unwrap_or_else(|| header_name(h));
                files.push((name, start..end));
            }
            _ => next_name = None,
        }
        at = start + size.div_ceil(512) * 512;
    }
    Ok(files)
}

fn text(field: &[u8]) -> String {
    let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    String::from_utf8_lossy(&field[..end]).into_owned()
}

fn header_name(h: &[u8]) -> String {
    let name = text(&h[..100]);
    let prefix = if &h[257..262] == b"ustar" { text(&h[345..500]) } else { String::new() };
    if prefix.is_empty() { name } else { format!("{prefix}/{name}") }
}

/// A size field: octal digits, or a big-endian number after a set high bit (GNU's base-256).
fn entry_size(h: &[u8]) -> Option<usize> {
    let field = &h[124..136];
    if field[0] & 0x80 != 0 {
        let mut n: u64 = u64::from(field[0] & 0x7f);
        for &b in &field[1..] {
            n = n.checked_mul(256)?.checked_add(u64::from(b))?;
        }
        return usize::try_from(n).ok();
    }
    let digits = text(field);
    let digits = digits.trim();
    if digits.is_empty() {
        return Some(0);
    }
    u64::from_str_radix(digits, 8).ok().and_then(|n| usize::try_from(n).ok())
}

/// The `path` of a pax header's records (`<length> path=<name>\n`).
fn pax_path(data: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(data);
    text.lines().find_map(|line| line.split_once(' ').and_then(|(_, kv)| kv.strip_prefix("path=")).map(str::to_string))
}

/// What a run of the module gave: its `run.json` and its tables, kept in the archive it came in.
#[derive(Clone)]
pub struct Output {
    /// The archive.
    pub tar: Vec<u8>,
    /// The engine's version, as `run.json` says.
    pub version: String,
    /// Whether the run finished and wrote its tables.
    pub ok: bool,
    pub error: Option<String>,
    /// What the engine left out (a part of the model not simulated).
    pub notes: Vec<String>,
    /// Each table's file name and where its bytes are in [`Self::tar`], in the module's order.
    pub tables: Vec<(String, std::ops::Range<usize>)>,
}

/// Without the archive's bytes, which can be hundreds of megabytes.
impl std::fmt::Debug for Output {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Output")
            .field("bytes", &self.tar.len())
            .field("version", &self.version)
            .field("ok", &self.ok)
            .field("error", &self.error)
            .field("notes", &self.notes)
            .field("tables", &self.tables.len())
            .finish()
    }
}

impl Output {
    /// Reads the module's answer: the archive of the tables and `run.json`.
    pub fn read(tar: Vec<u8>) -> Result<Self, String> {
        let files = index(&tar)?;
        let base = |n: &str| n.rsplit('/').next().unwrap_or(n).to_string();
        let report = files
            .iter()
            .find(|(n, _)| base(n) == "run.json")
            .and_then(|(_, r)| tar.get(r.clone()))
            .ok_or("the engine's module gave no run.json")?;
        let report: Value = serde_json::from_slice(report).map_err(|e| format!("the engine's run.json: {e}"))?;
        let strings = |key: &str| -> Vec<String> {
            report[key].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default()
        };
        let notes = strings("notes");
        let tables: Vec<(String, std::ops::Range<usize>)> =
            files.into_iter().filter(|(n, _)| base(n) != "run.json").map(|(n, r)| (base(&n), r)).collect();
        Ok(Output {
            version: report["version"].as_str().unwrap_or_default().to_string(),
            ok: report["ok"].as_bool().unwrap_or(false),
            error: report["error"].as_str().map(str::to_string),
            notes,
            tables,
            tar,
        })
    }

    /// A table's bytes, by its file name.
    pub fn table(&self, name: &str) -> Option<&[u8]> {
        self.tables.iter().find(|(n, _)| n == name).and_then(|(_, r)| self.tar.get(r.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_are_the_module_s() {
        assert_eq!(flags(true, false, false), 1);
        assert_eq!(flags(false, true, false), 2);
        assert_eq!(flags(true, true, true), 7);
    }

    #[test]
    fn an_input_archive_reads_back() {
        let files = vec![("file.cio".to_string(), b"cio".to_vec()), ("hru.con".to_string(), vec![7u8; 1500])];
        let tar = input_tar(&files).unwrap();
        assert_eq!(tar.len() % 512, 0);
        let back: Vec<(String, Vec<u8>)> = index(&tar).unwrap().into_iter().map(|(n, r)| (n, tar[r].to_vec())).collect();
        assert_eq!(back, files);
        assert!(input_tar(&[("x".repeat(101), Vec::new())]).is_err());
    }

    #[test]
    fn a_header_s_checksum_is_tar_s() {
        let tar = input_tar(&[("a".to_string(), b"b".to_vec())]).unwrap();
        let h = &tar[..512];
        let mut sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
        sum -= h[148..156].iter().map(|&b| u32::from(b)).sum::<u32>();
        sum += 8 * u32::from(b' ');
        assert_eq!(u32::from_str_radix(text(&h[148..154]).trim(), 8).unwrap(), sum);
    }

    #[test]
    fn the_module_s_answer_is_read_with_its_tables() {
        let report = br#"{"version":"1.2.0","ok":true,"error":null,"notes":["channels not routed (none)"],"tables":["basin_wb_aa.txt"]}"#;
        let tar =
            input_tar(&[("basin_wb_aa.txt".to_string(), b"title\nhead\n".to_vec()), ("run.json".to_string(), report.to_vec())]).unwrap();
        let out = Output::read(tar).unwrap();
        assert!(out.ok);
        assert_eq!(out.version, "1.2.0");
        assert_eq!(out.notes, ["channels not routed (none)"]);
        assert_eq!(out.tables.len(), 1);
        assert_eq!(out.table("basin_wb_aa.txt"), Some(&b"title\nhead\n"[..]));

        let failed = br#"{"version":"1.2.0","ok":false,"error":"file.cio: missing","notes":[],"tables":[]}"#;
        let out = Output::read(input_tar(&[("run.json".to_string(), failed.to_vec())]).unwrap()).unwrap();
        assert!(!out.ok);
        assert_eq!(out.error.as_deref(), Some("file.cio: missing"));
        assert!(Output::read(input_tar(&[("x".to_string(), Vec::new())]).unwrap()).is_err());
    }

    #[test]
    fn long_names_and_folders_are_read() {
        // A GNU long name, then an entry in a folder.
        let long = "a".repeat(120);
        let mut tar = input_tar(&[("././@LongLink".to_string(), long.as_bytes().to_vec())]).unwrap();
        tar.truncate(tar.len() - 1024);
        tar[156] = b'L';
        tar[148..156].copy_from_slice(b"        ");
        let sum: u32 = tar[..512].iter().map(|&b| u32::from(b)).sum();
        tar[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        tar.extend(input_tar(&[("x".to_string(), b"1".to_vec()), ("out/run.json".to_string(), b"{}".to_vec())]).unwrap());
        let names: Vec<String> = index(&tar).unwrap().into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, [long, "out/run.json".to_string()]);
    }

    /// The web build fetches the module the code pins: the same release and checksum.
    #[test]
    fn the_web_build_fetches_the_pinned_module() {
        let script = include_str!("../../../apps/rustgis-web/fetch-swat-wasm.sh");
        assert!(script.contains(&format!("RELEASE={}", crate::RELEASE)), "the fetch script's release");
        assert!(script.contains(MODULE_SHA256), "the fetch script's checksum");
        assert!(script.contains(MODULE), "the fetch script's destination");
    }
}
