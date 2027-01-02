//! The disk as the Progetto and the Giornale have to take it: whoever packed the
//! archive chose every file and every link inside it.

use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{absolute, Component, Path, PathBuf, Prefix};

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

/// The first link on the way to `percorso`, which starts from the folder `ombra`
/// was launched from if it is not absolute.
///
/// On the way the system takes, not on the one the text shows: Windows drops
/// `a/..` from a path without looking for `a`. One folder at a time from the top,
/// because to look past a link is to follow it. The folders that hold the current
/// one are not looked at: they are the caller's own. Another share counts as a
/// link, and is not looked at either: that alone would call its server.
pub(crate) fn primo_collegamento(percorso: &Path) -> io::Result<Option<PathBuf>> {
    // What has no absolute form, an empty path or, on Windows, one with a NUL,
    // opens nothing.
    let Ok(intero) = absolute(percorso) else {
        return Ok(None);
    };
    let qui = absolute(".")?;
    if su_un_altra_condivisione(&intero, &qui) {
        return Ok(Some(intero));
    }
    let tratti: Vec<&Path> = intero.ancestors().collect();
    for tratto in tratti.into_iter().rev().filter(|t| !qui.starts_with(t)) {
        let tratto = senza_flusso(tratto);
        match e_un_collegamento(&alla_lettera(&tratto)) {
            Ok(false) => {}
            Ok(true) => return Ok(Some(tratto)),
            // No file has a name the system does not take, so nothing is past it.
            Err(e) if e.kind() == ErrorKind::InvalidFilename => return Ok(None),
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}

/// Whether `intero` is on a share, and the current folder `qui` on another one or
/// on a disk. A relative path gets to another share only from a folder written as
/// `\\?\…` or `\\.\…`, where Windows does not stop the way up at the root.
///
/// In `\\?\unc\…` and `\\.\UNC\…` the root that `std` reads has no server in it,
/// and two servers would pass for one. A path with a root like these counts as on
/// another share, even when the path is local, such as `\\?\Volume{…}\…`.
fn su_un_altra_condivisione(intero: &Path, qui: &Path) -> bool {
    let radice = intero.components().next();
    let muta = matches!(radice, Some(Component::Prefix(p))
        if matches!(p.kind(), Prefix::Verbatim(_) | Prefix::DeviceNS(_)));
    (muta || radice != qui.components().next())
        && intero.as_os_str().as_encoded_bytes().starts_with(br"\\")
}

/// `percorso` without the stream that its last name can carry on NTFS: `rete:x` is
/// the stream `x` of `rete`. The link would be `rete`, and `lstat` would look for
/// `x`.
fn senza_flusso(percorso: &Path) -> PathBuf {
    match (percorso.file_name()).and_then(|n| n.to_str()?.split_once(':')) {
        Some((nome, _)) => percorso.with_file_name(nome),
        None => percorso.into(),
    }
}

/// `percorso`, absolute, with the prefix that makes Windows take its names as
/// they are. Without it the last one loses the dots and the spaces at its end,
/// and for a link called `rete ` the answer would be about `rete`.
fn alla_lettera(percorso: &Path) -> PathBuf {
    let mut parti = percorso.components();
    let Some(Component::Prefix(prefisso)) = parti.next() else {
        return percorso.into();
    };
    let mut testo = OsString::from(r"\\?\");
    match prefisso.kind() {
        Prefix::Disk(_) => testo.push(prefisso.as_os_str()),
        Prefix::UNC(server, cartella) => {
            testo.push(r"UNC\");
            testo.push(server);
            testo.push(r"\");
            testo.push(cartella);
        }
        // It has the prefix already, or it is a device and no folder.
        _ => return percorso.into(),
    }
    testo.push(parti.as_path());
    testo.into()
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

    #[test]
    fn il_flusso_di_un_file_e_quel_file() {
        for (percorso, atteso) in [
            ("meteo/rete:x", "meteo/rete"),
            ("meteo/rete::$INDEX_ALLOCATION", "meteo/rete"),
            ("meteo/rete", "meteo/rete"),
            ("me:teo/rete", "me:teo/rete"),
            ("/", "/"),
        ] {
            assert_eq!(senza_flusso(Path::new(percorso)), Path::new(atteso));
        }
    }

    /// Text only: no server is asked for.
    #[cfg(windows)]
    #[test]
    fn alla_lettera_lascia_i_nomi_come_sono() {
        for (percorso, atteso) in [
            (r"C:\progetto\coda ", r"\\?\C:\progetto\coda "),
            (r"C:\progetto\rete\", r"\\?\C:\progetto\rete"),
            (r"\\server\dati\rete", r"\\?\UNC\server\dati\rete"),
            (r"\\?\C:\progetto\rete", r"\\?\C:\progetto\rete"),
        ] {
            let trovato = alla_lettera(Path::new(percorso));
            assert_eq!(trovato.as_os_str(), atteso);
        }
    }

    /// Text only, as above.
    #[cfg(windows)]
    #[test]
    fn un_altra_condivisione_si_riconosce_dalla_radice() {
        let nas = r"\\?\UNC\nas\dati\progetto";
        for (intero, qui, atteso) in [
            (r"\\?\UNC\lontano\dati\prova.epw", nas, true),
            (r"\\?\UNC\nas\altri\prova.epw", nas, true),
            (r"\\lontano\dati\prova.epw", r"\\?\C:\progetto", true),
            (r"\\lontano", r"\\?\C:\progetto", true),
            (r"\\?\UNC\nas\dati\prova.epw", nas, false),
            (r"\\nas\dati\prova.epw", r"\\nas\dati\progetto", false),
            (r"\\?\C:\prova.epw", r"\\?\C:\progetto", false),
            (r"D:\prova.epw", nas, false),
            (
                r"\\?\unc\lontano\dati\prova.epw",
                r"\\?\unc\nas\dati\progetto",
                true,
            ),
            (
                r"\\.\UNC\lontano\dati\prova.epw",
                r"\\.\UNC\nas\dati\progetto",
                true,
            ),
        ] {
            let trovato = su_un_altra_condivisione(Path::new(intero), Path::new(qui));
            assert_eq!(trovato, atteso, "{intero} da {qui}");
        }
    }

    /// Stopped by its text, so no server is asked for. The test would pass even with
    /// the check after the walk: a server that is not there is a file not found.
    #[cfg(windows)]
    #[test]
    fn un_meteo_su_un_altra_condivisione_conta_come_collegato() {
        let percorso = Path::new(r"\\lontano\dati\prova.epw");
        let trovato = primo_collegamento(percorso).unwrap();
        assert_eq!(trovato.as_deref(), Some(percorso));
    }
}
