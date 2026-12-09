//! Einzelinstanz: Läuft Rui schon, landen neue Dateien als Tab im offenen
//! Fenster statt in einem zweiten.
//!
//! Wer zuerst startet, wird **Server** und horcht auf einem lokalen Socket.
//! Jeder weitere Start (`rui notiz.md`, Doppelklick im Dateimanager) ist
//! **Client**: Er schickt seine Pfade als eine JSON-Zeile hin, wartet auf
//! `ok` und beendet sich.
//!
//! | Plattform | Socket                                                    |
//! |-----------|-----------------------------------------------------------|
//! | macOS     | Datei in `$TMPDIR` (pro Benutzer, nur für ihn lesbar)     |
//! | Linux     | Datei in `$XDG_RUNTIME_DIR`, sonst abstrakter Namensraum |
//! | Windows   | Named Pipe `\\.\pipe\rui-…`                               |
//!
//! Der Name hängt am Konfigurationsordner: Tests und Bildschirmfotos mit
//! eigenem `RUI_CONFIG_DIR` stören die echte Instanz nicht.
//!
//! Zwei gleichzeitige Starts (der Dateimanager öffnet drei markierte
//! Dateien als drei Prozesse) dürfen nicht beide Server werden. Deshalb
//! läuft „verbinden, sonst Server werden“ unter einer Dateisperre im
//! Konfigurationsordner: Der zweite wartet, bis der erste horcht, und
//! verbindet sich dann mit ihm.

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use interprocess::local_socket::{
    GenericFilePath, GenericNamespaced, ListenerOptions, Name, Stream, prelude::*,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Antwort des Servers auf eine Anfrage.
const OK: &str = "ok";

/// Was ein zweiter Start dem laufenden Rui mitteilt.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    /// Absolute Pfade: Dateien öffnen sich als Tab, ein Ordner öffnet
    /// Quick Open darin. Leer heisst: nur das Fenster nach vorne holen.
    pub paths: Vec<PathBuf>,
}

/// Ergebnis von [`start`].
pub enum Start {
    /// Ein laufendes Rui hat die Anfrage übernommen. Dieser Prozess ist fertig.
    Forwarded,
    /// Dieser Prozess ist der erste: Er horcht ab jetzt auf weitere Starts.
    Primary(Server),
    /// Kein Socket möglich (z. B. Rechte). Rui läuft trotzdem, nur ohne
    /// Einzelinstanz.
    Alone(String),
}

/// Der horchende Socket des ersten Rui.
pub struct Server {
    listener: interprocess::local_socket::Listener,
}

impl Server {
    /// Nimmt in einem eigenen Thread Anfragen an und reicht jede an
    /// `on_request` weiter. Läuft, bis der Prozess endet.
    ///
    /// Jede Verbindung liest ein eigener kurzer Thread: Named Pipes (Windows)
    /// kennen keinen Lese-Timeout, und ein Client, der nichts schickt, darf
    /// die nächsten Starts nicht aufhalten.
    pub fn serve(self, on_request: impl Fn(Request) + Send + Sync + 'static) {
        let listener = self.listener;
        let on_request = std::sync::Arc::new(on_request);
        std::thread::Builder::new()
            .name("rui-instance".into())
            .spawn(move || {
                for conn in listener.incoming() {
                    let Ok(conn) = conn else { continue };
                    let on_request = on_request.clone();
                    let _ = std::thread::Builder::new()
                        .name("rui-instance-request".into())
                        .spawn(move || {
                            if let Some(request) = read_request(conn) {
                                on_request(request);
                            }
                        });
                }
            })
            .expect("Thread für die Einzelinstanz");
    }
}

/// Liest eine Anfrage und bestätigt sie. Ein Client, der Unsinn schickt
/// oder hängt, wird verworfen, ohne den Server aufzuhalten.
fn read_request(conn: Stream) -> Option<Request> {
    let _ = conn.set_recv_timeout(Some(Duration::from_secs(2)));
    let mut reader = BufReader::new(conn);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let request: Request = serde_json::from_str(line.trim()).ok()?;
    let _ = reader.get_mut().write_all(format!("{OK}\n").as_bytes());
    Some(request)
}

/// Ist schon ein Rui für `config_dir` da, bekommt es `request`, sonst wird
/// dieser Prozess der Server.
pub fn start(config_dir: &Path, request: &Request) -> Start {
    if let Err(e) = fs::create_dir_all(config_dir) {
        return Start::Alone(format!("{}: {e}", config_dir.display()));
    }
    // Ohne Kürzen öffnen: Unter Windows darf eine fremd gesperrte Datei
    // nicht abgeschnitten werden.
    let lock = match File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(config_dir.join("instance.lock"))
    {
        Ok(file) => file,
        Err(e) => return Start::Alone(format!("instance.lock: {e}")),
    };
    // Die Sperre fällt mit `lock` am Ende dieser Funktion – dann horcht
    // der Server schon, und ein wartender zweiter Start findet ihn.
    if let Err(e) = lock.lock() {
        return Start::Alone(format!("instance.lock: {e}"));
    }
    match forward(config_dir, request) {
        Ok(true) => return Start::Forwarded,
        Ok(false) => {}
        Err(e) => return Start::Alone(e.to_string()),
    }
    let listener = name(config_dir).and_then(|name| {
        ListenerOptions::new()
            .name(name)
            // Unter der Sperre ist eine vorhandene Socket-Datei immer eine
            // Leiche (ein laufender Server hätte geantwortet).
            .try_overwrite(true)
            .max_spin_time(Duration::from_secs(1))
            .create_sync()
    });
    match listener {
        Ok(listener) => Start::Primary(Server { listener }),
        Err(e) => Start::Alone(format!("{e}")),
    }
}

/// Schickt `request` an ein laufendes Rui. `Ok(false)`: Es läuft keines.
pub fn forward(config_dir: &Path, request: &Request) -> io::Result<bool> {
    let conn = match Stream::connect(name(config_dir)?) {
        Ok(conn) => conn,
        // Kein Server, oder nur noch seine Socket-Datei: beides heisst
        // „Rui läuft nicht“.
        Err(_) => return Ok(false),
    };
    // Unix: nicht ewig auf ein hängendes Rui warten. Named Pipes können
    // das nicht; dort antwortet der Server aus einem eigenen Thread.
    let _ = conn.set_recv_timeout(Some(Duration::from_secs(5)));
    let mut line = serde_json::to_string(request).map_err(io::Error::other)?;
    line.push('\n');
    let mut reader = BufReader::new(conn);
    reader.get_mut().write_all(line.as_bytes())?;
    let mut answer = String::new();
    match reader.read_line(&mut answer) {
        Ok(_) if answer.trim() == OK => Ok(true),
        // Antwortet nicht wie Rui: lieber ein eigenes Fenster als gar keins.
        _ => Ok(false),
    }
}

/// Kurzer, stabiler Schlüssel aus dem Konfigurationsordner. SHA-256 statt
/// `DefaultHasher`: Der ist zwischen Rust-Versionen nicht stabil, und ein
/// frisch aktualisiertes Rui muss das noch laufende alte finden.
fn key(config_dir: &Path) -> String {
    let absolute = std::path::absolute(config_dir).unwrap_or_else(|_| config_dir.to_path_buf());
    let digest = Sha256::digest(absolute.to_string_lossy().as_bytes());
    let hex: String = digest[..6].iter().map(|b| format!("{b:02x}")).collect();
    format!("rui-{hex}")
}

/// Der Socket-Name für `config_dir` auf dieser Plattform.
fn name(config_dir: &Path) -> io::Result<Name<'static>> {
    let key = key(config_dir);
    if let Some(dir) = private_dir() {
        return dir.join(format!("{key}.sock")).to_fs_name::<GenericFilePath>();
    }
    std::ffi::OsString::from(format!("{key}.sock")).to_ns_name::<GenericNamespaced>()
}

/// Ein Ordner, den nur der Benutzer selbst sieht, für die Socket-Datei.
/// Unix-Sockets vertragen keine langen Pfade (macOS: 104 Bytes).
fn private_dir() -> Option<PathBuf> {
    let dir = if cfg!(target_os = "macos") {
        // Der Temp-Ordner des Benutzers (/var/folders/…/T, Modus 700) – vom
        // System gefragt, nicht aus `$TMPDIR`: tmux oder Nix setzen dort
        // eigene Ordner, und das Terminal fände das laufende Rui nicht.
        darwin_user_temp_dir()
    } else if cfg!(unix) {
        std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)
    } else {
        None
    }?;
    (dir.is_dir() && dir.as_os_str().len() < 70).then_some(dir)
}

#[cfg(target_os = "macos")]
fn darwin_user_temp_dir() -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let mut buf = vec![0u8; 1024];
    // SAFETY: confstr schreibt höchstens `buf.len()` Bytes inkl. Null.
    let len = unsafe {
        libc::confstr(
            libc::_CS_DARWIN_USER_TEMP_DIR,
            buf.as_mut_ptr().cast(),
            buf.len(),
        )
    };
    if len == 0 || len > buf.len() {
        return Some(std::env::temp_dir());
    }
    buf.truncate(len - 1);
    Some(PathBuf::from(std::ffi::OsString::from_vec(buf)))
}

#[cfg(not(target_os = "macos"))]
fn darwin_user_temp_dir() -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn request(paths: &[&str]) -> Request {
        Request {
            paths: paths.iter().map(PathBuf::from).collect(),
        }
    }

    #[test]
    fn schluessel_ist_stabil_und_kurz() {
        let a = key(Path::new("/home/jonas/.config/rui"));
        assert_eq!(a, key(Path::new("/home/jonas/.config/rui")));
        assert_ne!(a, key(Path::new("/home/anna/.config/rui")));
        assert_eq!(a.len(), "rui-".len() + 12);
    }

    #[test]
    fn zweiter_start_landet_beim_ersten() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config");

        let Start::Primary(server) = start(&config, &request(&[])) else {
            panic!("der erste Start muss Server werden");
        };
        let (tx, rx) = mpsc::channel();
        server.serve(move |r| tx.send(r).unwrap());

        let second = request(&["/tmp/a.txt", "/tmp/ordner"]);
        assert!(matches!(start(&config, &second), Start::Forwarded));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), second);

        // Auch ein leerer Start (nur nach vorne holen) kommt an.
        assert!(forward(&config, &request(&[])).unwrap());
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            request(&[])
        );
    }

    #[test]
    fn ohne_server_wird_niemand_bedient() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!forward(&dir.path().join("config"), &request(&["/x"])).unwrap());
    }

    #[test]
    fn gleichzeitige_starts_ergeben_genau_einen_server() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config");
        let (tx, rx) = mpsc::channel();
        let handles: Vec<_> = (0..6)
            .map(|n| {
                let config = config.clone();
                let tx = tx.clone();
                std::thread::spawn(move || {
                    match start(&config, &request(&[&format!("/f{n}")])) {
                        Start::Primary(server) => {
                            let tx = tx.clone();
                            server.serve(move |r| tx.send(r).unwrap());
                            "primary"
                        }
                        Start::Forwarded => "forwarded",
                        Start::Alone(e) => panic!("{e}"),
                    }
                })
            })
            .collect();
        let roles: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        assert_eq!(roles.iter().filter(|r| **r == "primary").count(), 1);
        for _ in 0..5 {
            rx.recv_timeout(Duration::from_secs(5)).unwrap();
        }
    }

    #[cfg(unix)]
    #[test]
    fn liegengebliebene_socket_datei_stoert_nicht() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config");
        // Ein abgestürztes Rui hinterlässt seine Socket-Datei.
        if let Some(private) = private_dir() {
            let leiche = private.join(format!("{}.sock", key(&config)));
            fs::write(&leiche, b"").unwrap();
            assert!(matches!(start(&config, &request(&[])), Start::Primary(_)));
            let _ = fs::remove_file(leiche);
        }
    }
}
