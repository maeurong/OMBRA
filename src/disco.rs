//! The disk as the Progetto and the Giornale have to take it: whoever packed the
//! archive chose every file and every link inside it.

use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::Path;

/// Whether `percorso` is a symbolic link or, on Windows, a junction.
///
/// What is not there is not a link. Any other error goes back to the caller and
/// is not a no: a write can go through a link that does not show its attributes.
pub(crate) fn e_un_collegamento(percorso: &Path) -> io::Result<bool> {
    match std::fs::symlink_metadata(percorso) {
        Ok(m) => Ok(m.is_symlink()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// Creates the file `percorso`, with `testo` in it, in place of the one it finds.
///
/// In place of it, and not by emptying it: `e_un_collegamento` does not see a
/// hard link, and emptying a file empties it under all its names. The new file
/// is written beside the old one and only then takes its name, so that the old
/// one is still there when the new one cannot be created or written.
pub(crate) fn crea_da_capo(percorso: &Path, testo: &str) -> io::Result<File> {
    // Opened for writing and closed again: `rename` replaces a read-only file
    // too, and that one has to be refused.
    match OpenOptions::new().write(true).open(percorso).map(drop) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let provvisorio = percorso.with_file_name(format!("ombra-{}.tmp", std::process::id()));
    // The caller names `percorso`, and with that file there is nothing wrong here.
    let mut file = File::create_new(&provvisorio)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", provvisorio.display())))?;
    let scritto = file.write_all(testo.as_bytes());
    if let Err(e) = scritto.and_then(|()| std::fs::rename(&provvisorio, percorso)) {
        let _ = std::fs::remove_file(&provvisorio);
        return Err(e);
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_un_percorso_che_non_c_e_passa_per_non_collegato() {
        assert!(!e_un_collegamento(Path::new("mai-creato")).unwrap());
        // No system takes a NUL in a path, so this one fails on all three.
        assert!(e_un_collegamento(Path::new("a\0b")).is_err());
    }
}
