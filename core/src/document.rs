//! Laden und Speichern von Textdateien.
//!
//! Übernommen aus `src-tauri/src/document.rs` (Rui 0.6.x), ohne Tauri.
//!
//! Der Editor arbeitet ausschliesslich mit UTF-8 und LF.
//! Encoding und Zeilenende der Originaldatei werden hier erkannt, im
//! Dokument mitgeführt und beim Speichern wiederhergestellt — sonst
//! schreibt der Editor stillschweigend fremde Dateien um.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use sha2::{Digest, Sha256};

/// Ab dieser Grösse fragt die Oberfläche nach, bevor sie öffnet
/// (`open_file(.., force: false)` liefert dann `LARGE_FILE:<bytes>`).
pub const LARGE_FILE_BYTES: u64 = 25 * 1024 * 1024;

/// Serialisiert den kurzen Bereich zwischen Versionsprüfung und Commit.
/// Eindeutige Temp-Dateien verhindern zwar gemischte Inhalte; erst dieses
/// Lock sorgt aber dafür, dass zwei Rui-Saves mit derselben Ausgangsversion
/// nicht beide erfolgreich sein können.
static SAVE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileVersion {
    pub modified_secs: u64,
    pub modified_nanos: u32,
    pub len: u64,
    pub metadata: u32,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavePrecondition {
    Unchanged { version: FileVersion },
    Missing,
    Any,
}

#[derive(Debug, Clone)]
pub struct SaveOutcome {
    pub mtime_ms: u64,
    pub version: FileVersion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    Crlf,
    Cr,
}

impl LineEnding {
    /// Plattform-Default für neue Dateien.
    pub fn platform_default() -> Self {
        if cfg!(windows) {
            LineEnding::Crlf
        } else {
            LineEnding::Lf
        }
    }

    /// Häufigstes Zeilenende gewinnt. Gemischte Dateien werden beim
    /// Speichern damit vereinheitlicht — das ist gewollt und sichtbar,
    /// weil das erkannte Ending in der Statusleiste steht.
    fn detect(text: &str) -> Self {
        let mut crlf = 0usize;
        let mut lf = 0usize;
        let mut cr = 0usize;
        let bytes = text.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b'\r' => {
                    if bytes.get(i + 1) == Some(&b'\n') {
                        crlf += 1;
                        i += 1;
                    } else {
                        cr += 1;
                    }
                }
                b'\n' => lf += 1,
                _ => {}
            }
            i += 1;
        }
        if crlf == 0 && lf == 0 && cr == 0 {
            return Self::platform_default();
        }
        if crlf >= lf && crlf >= cr {
            LineEnding::Crlf
        } else if lf >= cr {
            LineEnding::Lf
        } else {
            LineEnding::Cr
        }
    }
}

#[derive(Debug, Clone)]
pub struct Document {
    /// Absoluter Pfad, `None` bei einem noch nie gespeicherten Puffer.
    pub path: Option<String>,
    /// Inhalt in UTF-8, immer auf LF normalisiert.
    pub content: String,
    /// Encoding-Label nach WHATWG, z. B. `UTF-8` oder `windows-1252`.
    pub encoding: String,
    /// Ob die Originaldatei eine Byte Order Mark hatte.
    pub bom: bool,
    pub line_ending: LineEnding,
    pub read_only: bool,
    /// mtime in Millisekunden, um externe Änderungen zu erkennen.
    pub mtime_ms: u64,
    /// Hochauflösende Metadaten plus SHA-256 für Save-Konflikte.
    pub version: FileVersion,
}

fn version_from_metadata(meta: &fs::Metadata) -> Result<FileVersion, String> {
    let modified = meta
        .modified()
        .map_err(|e| format!("Änderungszeit nicht lesbar: {e}"))?
        .duration_since(UNIX_EPOCH)
        .map_err(|e| format!("Ungültige Änderungszeit: {e}"))?;
    Ok(FileVersion {
        modified_secs: modified.as_secs(),
        modified_nanos: modified.subsec_nanos(),
        len: meta.len(),
        metadata: metadata_marker(meta),
        fingerprint: String::new(),
    })
}

#[cfg(unix)]
fn metadata_marker(meta: &fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode()
}

#[cfg(windows)]
fn metadata_marker(meta: &fs::Metadata) -> u32 {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes()
}

#[cfg(not(any(unix, windows)))]
fn metadata_marker(_meta: &fs::Metadata) -> u32 {
    0
}

fn file_version(path: &Path) -> Result<FileVersion, String> {
    let mut file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let before = version_from_metadata(
        &file
            .metadata()
            .map_err(|e| format!("{}: {e}", path.display()))?,
    )?;
    let mut bytes = Vec::with_capacity(before.len.min(usize::MAX as u64) as usize);
    file.read_to_end(&mut bytes)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let mut after = version_from_metadata(
        &file
            .metadata()
            .map_err(|e| format!("{}: {e}", path.display()))?,
    )?;
    if before != after {
        return Err("FILE_CHANGED_DURING_READ".to_string());
    }
    after.fingerprint = fingerprint(&bytes);
    Ok(after)
}

fn fingerprint(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn mtime_ms(version: &FileVersion) -> u64 {
    version.modified_secs.saturating_mul(1000) + u64::from(version.modified_nanos / 1_000_000)
}

/// Erkennt das Encoding: erst BOM, dann gültiges UTF-8, dann statistisches
/// Raten.
///
/// Gültiges UTF-8 wird ohne Detektor übernommen: Die Prüfung läuft mit
/// mehreren GB/s, chardetng über eine 50-MB-Datei dagegen Sekunden. Reines
/// ASCII gilt damit als UTF-8 (früher riet chardetng windows-1252); die Bytes
/// sind dieselben, nur neue Sonderzeichen landen jetzt als UTF-8 in der Datei.
///
/// chardetng ist derselbe Detektor, den Firefox für Seiten ohne
/// Encoding-Angabe verwendet — für die CP1252-/Latin-1-Textdateien, die
/// unter Windows herumliegen, ist das die beste verfügbare Schätzung.
fn decode(bytes: Vec<u8>) -> (String, &'static encoding_rs::Encoding, bool) {
    if let Some((enc, bom_len)) = encoding_rs::Encoding::for_bom(&bytes) {
        let (text, _) = enc.decode_without_bom_handling(&bytes[bom_len..]);
        return (text.into_owned(), enc, true);
    }
    let bytes = match String::from_utf8(bytes) {
        Ok(text) => return (text, encoding_rs::UTF_8, false),
        Err(e) => e.into_bytes(),
    };

    let mut detector = chardetng::EncodingDetector::new();
    detector.feed(&bytes, true);
    let enc = detector.guess(None, true);
    let (text, _, _) = enc.decode(&bytes);
    (text.into_owned(), enc, false)
}

pub fn open_file(path: String, force: bool) -> Result<Document, String> {
    let path_buf = PathBuf::from(&path);
    let mut file = fs::File::open(&path_buf).map_err(|e| format!("{path}: {e}"))?;
    let meta = file.metadata().map_err(|e| format!("{path}: {e}"))?;

    if meta.is_dir() {
        return Err(format!("{path} ist ein Verzeichnis."));
    }
    if !force && meta.len() > LARGE_FILE_BYTES {
        // Vom Frontend als Rückfrage behandelt, nicht als Fehler.
        return Err(format!("LARGE_FILE:{}", meta.len()));
    }

    let before = version_from_metadata(&meta)?;
    let mut bytes = Vec::with_capacity(meta.len().min(usize::MAX as u64) as usize);
    file.read_to_end(&mut bytes)
        .map_err(|e| format!("{path}: {e}"))?;
    let after_meta = file.metadata().map_err(|e| format!("{path}: {e}"))?;
    let mut version = version_from_metadata(&after_meta)?;
    if before != version {
        return Err("FILE_CHANGED_DURING_READ".to_string());
    }
    version.fingerprint = fingerprint(&bytes);
    let (raw, encoding, bom) = decode(bytes);
    let line_ending = LineEnding::detect(&raw);

    // Der Editor sieht ausschliesslich LF. Ohne `\r` kein zweiter Durchgang.
    let content = if raw.contains('\r') {
        raw.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        raw
    };

    Ok(Document {
        path: Some(path_buf.to_string_lossy().into_owned()),
        content,
        encoding: encoding.name().to_string(),
        bom,
        line_ending,
        read_only: after_meta.permissions().readonly(),
        mtime_ms: mtime_ms(&version),
        version,
    })
}

/// Wendet Zeilenende und Encoding an und liefert die schreibfertigen Bytes.
pub fn encode_with_endings(
    content: String,
    encoding: &str,
    bom: bool,
    line_ending: LineEnding,
) -> Result<Vec<u8>, String> {
    let with_endings = match line_ending {
        LineEnding::Lf => content,
        LineEnding::Crlf => content.replace('\n', "\r\n"),
        LineEnding::Cr => content.replace('\n', "\r"),
    };

    let enc = encoding_rs::Encoding::for_label(encoding.as_bytes())
        .ok_or_else(|| format!("Unbekanntes Encoding: {encoding}"))?;
    if bom && !matches!(enc.name(), "UTF-8" | "UTF-16LE" | "UTF-16BE") {
        return Err(format!("{} unterstützt keine Byte Order Mark.", enc.name()));
    }
    let (encoded, _, had_errors) = enc.encode(&with_endings);
    if had_errors {
        return Err(format!("ENCODING_UNREPRESENTABLE:{}", enc.name()));
    }

    let mut out: Vec<u8> = Vec::with_capacity(encoded.len() + 3);
    if bom {
        match enc.name() {
            "UTF-8" => out.extend_from_slice(&[0xEF, 0xBB, 0xBF]),
            "UTF-16LE" => out.extend_from_slice(&[0xFF, 0xFE]),
            "UTF-16BE" => out.extend_from_slice(&[0xFE, 0xFF]),
            _ => {}
        }
    }
    out.extend_from_slice(&encoded);
    Ok(out)
}

/// Löst nur den letzten Symlink auf. So bleibt der Link selbst bestehen und
/// Rui ersetzt die Datei, auf die er zeigt. Auch ein relativer oder noch
/// dangling Link bekommt dieselbe Semantik wie ein normaler Schreibzugriff.
fn final_write_target(path: &Path) -> Result<PathBuf, String> {
    let mut current = path.to_path_buf();
    for _ in 0..40 {
        match fs::symlink_metadata(&current) {
            Ok(meta) if meta.file_type().is_symlink() => {
                let link =
                    fs::read_link(&current).map_err(|e| format!("{}: {e}", current.display()))?;
                current = if link.is_absolute() {
                    link
                } else {
                    current
                        .parent()
                        .unwrap_or_else(|| Path::new("."))
                        .join(link)
                };
            }
            Ok(meta) if meta.is_dir() => {
                return Err(format!("{} ist ein Verzeichnis.", current.display()));
            }
            Ok(_) => return Ok(current),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(current),
            Err(e) => return Err(format!("{}: {e}", current.display())),
        }
    }
    Err(format!("{}: zu viele Symlink-Ebenen.", path.display()))
}

fn verify_precondition(path: &Path, precondition: &SavePrecondition) -> Result<bool, String> {
    if matches!(precondition, SavePrecondition::Any) {
        return match fs::metadata(path) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(format!("{}: {e}", path.display())),
        };
    }
    let actual = match fs::metadata(path) {
        Ok(_) => Some(file_version(path)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let valid = match precondition {
        SavePrecondition::Unchanged { version } => actual.as_ref() == Some(version),
        SavePrecondition::Missing => actual.is_none(),
        SavePrecondition::Any => unreachable!(),
    };
    if !valid {
        return Err("FILE_CHANGED".to_string());
    }
    Ok(actual.is_some())
}

#[cfg(windows)]
fn commit_temp(temp: &Path, target: &Path, target_exists: bool) -> std::io::Result<()> {
    use std::iter::once;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_NORMAL, MOVEFILE_WRITE_THROUGH, MoveFileExW, ReplaceFileW,
        SetFileAttributesW,
    };

    let temp_w: Vec<u16> = temp.as_os_str().encode_wide().chain(once(0)).collect();
    let target_w: Vec<u16> = target.as_os_str().encode_wide().chain(once(0)).collect();
    unsafe {
        if SetFileAttributesW(temp_w.as_ptr(), FILE_ATTRIBUTE_NORMAL) == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let ok = if target_exists {
            ReplaceFileW(
                target_w.as_ptr(),
                temp_w.as_ptr(),
                std::ptr::null(),
                0,
                std::ptr::null(),
                std::ptr::null(),
            )
        } else {
            MoveFileExW(temp_w.as_ptr(), target_w.as_ptr(), MOVEFILE_WRITE_THROUGH)
        };
        if ok == 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
}

#[cfg(not(windows))]
fn commit_temp(temp: &Path, target: &Path, target_exists: bool) -> std::io::Result<()> {
    if target_exists {
        fs::rename(temp, target)
    } else {
        // Der globale Rui-Lock schliesst interne Rennen. Ein externer
        // Prozess könnte nach der Prüfung dennoch ein Ziel anlegen; ein
        // Hardlink-Commit verhindert, dass wir es dabei überschreiben.
        fs::hard_link(temp, target)?;
        let _ = fs::remove_file(temp);
        Ok(())
    }
}

/// Erst in eine eindeutige Nachbardatei schreiben, dann plattformgerecht
/// ersetzen. Die Ausgangsversion wird unmittelbar vor dem Commit geprüft.
pub fn write_atomic(
    path: &Path,
    bytes: &[u8],
    precondition: SavePrecondition,
) -> Result<SaveOutcome, String> {
    let _guard = SAVE_LOCK
        .lock()
        .map_err(|_| "Interne Speichersperre ist beschädigt.".to_string())?;
    let target = final_write_target(path)?;
    let dir = target.parent().unwrap_or_else(|| Path::new("."));
    let old_meta = fs::metadata(&target).ok();
    let mut builder = tempfile::Builder::new();
    builder.prefix(".rui-").suffix(".tmp");
    #[cfg(unix)]
    if old_meta.is_none() {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o666));
    }
    let mut temp = builder
        .tempfile_in(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?;

    temp.write_all(bytes).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    if let Some(meta) = &old_meta {
        temp.as_file()
            .set_permissions(meta.permissions())
            .map_err(|e| format!("Dateirechte konnten nicht übernommen werden: {e}"))?;
    }
    temp.as_file().sync_all().map_err(|e| e.to_string())?;
    let mut committed_version = version_from_metadata(
        &temp
            .as_file()
            .metadata()
            .map_err(|e| format!("Temp-Datei nicht prüfbar: {e}"))?,
    )?;
    committed_version.fingerprint = fingerprint(bytes);

    let target_exists = verify_precondition(&target, &precondition)?;
    let temp_path = temp.into_temp_path();
    commit_temp(temp_path.as_ref(), &target, target_exists)
        .map_err(|e| format!("{}: {e}", target.display()))?;

    #[cfg(unix)]
    if let Ok(folder) = fs::File::open(dir) {
        // Einige Dateisysteme unterstützen fsync auf Ordnern nicht. Der
        // Datei-Commit ist dann trotzdem erfolgt; daraus darf kein falscher
        // Eindruck eines ungeschriebenen Puffers entstehen.
        let _ = folder.sync_all();
    }

    // Nach dem Commit darf ein Fehler beim erneuten Stat nicht als
    // fehlgeschlagener Write erscheinen: Die Datei ist bereits ersetzt.
    let version = file_version(&target).unwrap_or(committed_version);
    Ok(SaveOutcome {
        mtime_ms: mtime_ms(&version),
        version,
    })
}

/// Kodiert `content` (UTF-8, LF) wie die Originaldatei und schreibt atomar.
pub fn save_file(
    path: String,
    content: String,
    encoding: String,
    bom: bool,
    line_ending: LineEnding,
    precondition: SavePrecondition,
) -> Result<SaveOutcome, String> {
    let path_buf = PathBuf::from(&path);
    let bytes = encode_with_endings(content, &encoding, bom, line_ending)?;
    write_atomic(&path_buf, &bytes, precondition)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_reste(dir: &Path) -> Vec<PathBuf> {
        fs::read_dir(dir)
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with(".rui-"))
            })
            .collect()
    }

    #[test]
    fn atomar_ersetzt_bestehende_datei() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("überraschung.txt");
        fs::write(&path, "alt").unwrap();
        let version = file_version(&path).unwrap();

        let result = write_atomic(
            &path,
            b"neuer inhalt",
            SavePrecondition::Unchanged { version },
        )
        .unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"neuer inhalt");
        assert_eq!(result.version, file_version(&path).unwrap());
        assert!(temp_reste(dir.path()).is_empty());
    }

    #[test]
    fn fremde_revision_wird_nicht_ueberschrieben() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("text.txt");
        fs::write(&path, "basis").unwrap();
        let expected = file_version(&path).unwrap();
        fs::write(&path, "fremde und laengere aenderung").unwrap();

        let error = write_atomic(
            &path,
            b"rui",
            SavePrecondition::Unchanged { version: expected },
        )
        .unwrap_err();

        assert_eq!(error, "FILE_CHANGED");
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "fremde und laengere aenderung"
        );
        assert!(temp_reste(dir.path()).is_empty());
    }

    #[test]
    fn fingerprint_erkennt_gleich_lange_aenderung_mit_gleicher_mtime() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gleich.txt");
        fs::write(&path, "ABCDE").unwrap();
        let expected = file_version(&path).unwrap();
        fs::write(&path, "VWXYZ").unwrap();
        let mtime =
            UNIX_EPOCH + std::time::Duration::new(expected.modified_secs, expected.modified_nanos);
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_times(fs::FileTimes::new().set_modified(mtime))
            .unwrap();

        assert_eq!(
            write_atomic(
                &path,
                b"RUI!!",
                SavePrecondition::Unchanged { version: expected },
            )
            .unwrap_err(),
            "FILE_CHANGED"
        );
        assert_eq!(fs::read_to_string(path).unwrap(), "VWXYZ");
    }

    #[test]
    fn neues_ziel_wird_nicht_ueberschrieben() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("neu.txt");
        fs::write(&path, "inzwischen angelegt").unwrap();

        assert_eq!(
            write_atomic(&path, b"rui", SavePrecondition::Missing).unwrap_err(),
            "FILE_CHANGED"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "inzwischen angelegt");
    }

    #[test]
    fn zwei_saves_mit_gleicher_basis_lassen_nur_einen_durch() {
        use std::sync::{Arc, Barrier};

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("konkurrenz.txt");
        fs::write(&path, "basis").unwrap();
        let version = file_version(&path).unwrap();
        let barrier = Arc::new(Barrier::new(3));

        let handles: Vec<_> = [b"erste version".as_slice(), b"zweitefassung".as_slice()]
            .into_iter()
            .map(|bytes| {
                let path = path.clone();
                let barrier = Arc::clone(&barrier);
                let bytes = bytes.to_vec();
                let expected = version.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    write_atomic(
                        &path,
                        &bytes,
                        SavePrecondition::Unchanged { version: expected },
                    )
                })
            })
            .collect();
        barrier.wait();
        let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();

        assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
        assert_eq!(results.iter().filter(|result| result.is_err()).count(), 1);
        let final_bytes = fs::read(&path).unwrap();
        assert!(final_bytes == b"erste version" || final_bytes == b"zweitefassung");
        assert!(temp_reste(dir.path()).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn unix_rechte_und_symlink_bleiben_erhalten() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("ziel.txt");
        let link = dir.path().join("link.txt");
        fs::write(&target, "alt").unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o751)).unwrap();
        symlink("ziel.txt", &link).unwrap();
        let version = file_version(&link).unwrap();

        write_atomic(&link, b"neu", SavePrecondition::Unchanged { version }).unwrap();

        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_to_string(&target).unwrap(), "neu");
        assert_eq!(fs::metadata(&target).unwrap().mode() & 0o7777, 0o751);
    }

    #[cfg(unix)]
    #[test]
    fn neue_datei_respektiert_umask_wie_file_create() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let referenz = dir.path().join("referenz.txt");
        let neu = dir.path().join("neu.txt");
        fs::write(&referenz, "x").unwrap();
        write_atomic(&neu, b"x", SavePrecondition::Missing).unwrap();

        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&neu), mode(&referenz));
    }

    #[test]
    fn erkennt_dominantes_zeilenende() {
        assert_eq!(LineEnding::detect("a\r\nb\r\nc\n"), LineEnding::Crlf);
        assert_eq!(LineEnding::detect("a\nb\nc\r\n"), LineEnding::Lf);
        assert_eq!(LineEnding::detect("a\rb\rc"), LineEnding::Cr);
        assert_eq!(
            LineEnding::detect("ohne umbruch"),
            LineEnding::platform_default()
        );
    }

    #[test]
    fn utf8_bom_wird_erkannt_und_entfernt() {
        let bytes = [0xEF, 0xBB, 0xBF, b'h', b'i'];
        let (text, enc, bom) = decode(bytes.to_vec());
        assert_eq!(text, "hi");
        assert_eq!(enc.name(), "UTF-8");
        assert!(bom);
    }

    #[test]
    fn cp1252_umlaute_ueberleben_den_roundtrip() {
        // 0xFC ist "ü" in windows-1252 und als UTF-8 ungültig.
        let bytes = [b'f', 0xFC, b'r', b' ', b'd', b'a', b's'];
        let (text, enc, _) = decode(bytes.to_vec());
        assert_eq!(text, "für das");
        let (back, _, errors) = enc.encode(&text);
        assert!(!errors);
        assert_eq!(back.as_ref(), &bytes);
    }

    /// Jede Datei aus `testdaten/` muss Byte für Byte so zurückkommen, wie
    /// sie gelesen wurde: Encoding, BOM und Zeilenende bleiben erhalten.
    #[test]
    fn testdaten_ueberleben_den_roundtrip() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../testdaten");
        let mut seen = 0;
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let original = fs::read(&path).unwrap();
            let doc = open_file(path.to_string_lossy().into_owned(), false).unwrap();
            assert!(!doc.content.contains('\r'), "{}", path.display());
            let back =
                encode_with_endings(doc.content, &doc.encoding, doc.bom, doc.line_ending).unwrap();
            assert_eq!(back, original, "{}", path.display());
            seen += 1;
        }
        assert!(seen >= 2);
    }

    #[test]
    fn testdaten_werden_richtig_erkannt() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../testdaten");
        let bom = open_file(
            dir.join("utf8-bom.md").to_string_lossy().into_owned(),
            false,
        )
        .unwrap();
        assert_eq!(
            (bom.encoding.as_str(), bom.bom, bom.line_ending),
            ("UTF-8", true, LineEnding::Lf)
        );
        assert!(bom.content.starts_with("# Überschrift"));
        let cp = open_file(
            dir.join("windows-1252.txt").to_string_lossy().into_owned(),
            false,
        )
        .unwrap();
        assert_eq!(
            (cp.encoding.as_str(), cp.bom, cp.line_ending),
            ("windows-1252", false, LineEnding::Crlf)
        );
        assert!(cp.content.contains("Äpfel, Öl und Übermut"));
    }

    #[test]
    fn bom_wird_nur_fuer_passende_encodings_akzeptiert() {
        assert!(encode_with_endings("text".into(), "UTF-8", true, LineEnding::Lf).is_ok());
        assert!(
            encode_with_endings("text".into(), "windows-1252", true, LineEnding::Lf)
                .unwrap_err()
                .contains("keine Byte Order Mark")
        );
    }
}
