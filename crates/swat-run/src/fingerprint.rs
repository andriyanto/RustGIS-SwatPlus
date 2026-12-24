//! A fingerprint of a project's input files, the same for a run of the program and a run of the
//! WebAssembly module.

/// A fingerprint of a project's input files: the SHA-256, in hexadecimal, of each file's name, its
/// length and its bytes, in the order given (sorted by name for the same answer from the same
/// files). Two runs with the same fingerprint and the same engine version read the same inputs.
pub fn digest(files: &[(String, Vec<u8>)]) -> String {
    let mut sorted: Vec<&(String, Vec<u8>)> = files.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut f = Fingerprint::default();
    for (name, bytes) in sorted {
        f.add(name, bytes);
    }
    f.finish()
}

/// [`digest`] a file at a time, so a large project's files needn't all be held at once: add them
/// in name order (a `BTreeMap`'s) for the same answer.
#[derive(Default)]
pub struct Fingerprint(sha2::Sha256);

impl Fingerprint {
    /// Adds a file.
    pub fn add(&mut self, name: &str, bytes: &[u8]) {
        use sha2::Digest;
        self.0.update(name.as_bytes());
        self.0.update([0]);
        self.0.update((bytes.len() as u64).to_le_bytes());
        self.0.update(bytes);
    }

    /// The fingerprint of the files added, in hexadecimal.
    pub fn finish(self) -> String {
        use sha2::Digest;
        self.0.finalize().iter().map(|b| format!("{b:02x}")).collect()
    }
}
