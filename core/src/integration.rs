//! Rui im Betriebssystem einhängen: `rui` als Befehl im Terminal und (unter
//! Linux) die Anmeldung als Programm für Textdateien.
//!
//! Die Installer erledigen das beim Installieren (`install.sh`, Windows-
//! Setup, MSI). Dieses Modul ist für alles ohne Installer: die portable
//! `rui.exe`, eine von Hand entpackte Linux-Binary und die Mac-App, die man
//! nur in den Programme-Ordner zieht. Aus 0.6.x übernommen
//! (`src-tauri/src/integration.rs`) und um macOS ergänzt.
//!
//! |              | macOS und Linux                   | Windows                        |
//! |--------------|-----------------------------------|--------------------------------|
//! | im Terminal  | Symlink `~/.local/bin/rui`        | Ordner der `rui.exe` im Benutzer-`PATH` |
//! | Dateitypen   | Linux: `.desktop`; macOS: die App | der Installer                  |
//!
//! Nichts wird systemweit geschrieben, alles liegt im Benutzerprofil.

use std::path::{Path, PathBuf};

/// Ob `rui` im Terminal diese Rui-Kopie startet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliStatus {
    /// Der Symlink (macOS/Linux) bzw. der Ordner im `PATH` (Windows).
    pub location: PathBuf,
    /// Eingerichtet und zeigt auf die laufende Binary.
    pub installed: bool,
    /// `rui` startet eine andere Kopie (dorthin zeigt der Link).
    pub other: Option<PathBuf>,
    /// Steht der Ordner im `PATH`? Sonst findet die Shell den Link nicht.
    pub in_path: bool,
}

fn own_exe() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| e.to_string())
}

// ------------------------------------------------------- macOS und Linux

#[cfg(unix)]
mod unix {
    use super::*;
    use std::fs;

    pub(super) fn home() -> Result<PathBuf, String> {
        dirs::home_dir().ok_or_else(|| "no home directory".to_string())
    }

    /// `~/.local/bin`: unter Linux XDG-Standard und meist schon im `PATH`,
    /// auf dem Mac der Ort, den auch andere Werkzeuge nehmen.
    pub fn bin_dir() -> Result<PathBuf, String> {
        Ok(home()?.join(".local/bin"))
    }

    pub fn link_path() -> Result<PathBuf, String> {
        Ok(bin_dir()?.join("rui"))
    }

    fn in_path(dir: &Path) -> bool {
        std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).any(|entry| entry == dir))
            .unwrap_or(false)
    }

    pub fn cli_status() -> Result<CliStatus, String> {
        cli_status_for(&link_path()?, &own_exe()?)
    }

    pub(super) fn cli_status_for(link: &Path, own: &Path) -> Result<CliStatus, String> {
        let target = fs::read_link(link).ok();
        let other = match &target {
            Some(t) if t != own => Some(t.clone()),
            // Eine echte Datei (kein Link) mit dem Namen ist auch „ein anderes“.
            None if link.exists() => Some(link.to_path_buf()),
            _ => None,
        };
        Ok(CliStatus {
            location: link.to_path_buf(),
            installed: target.as_deref() == Some(own),
            other,
            in_path: link.parent().is_some_and(in_path),
        })
    }

    /// Legt `~/.local/bin/rui` als Symlink auf die laufende Binary an.
    /// Symlink statt Kopie: Ein Update der App gilt sofort auch im Terminal.
    pub fn install_cli() -> Result<CliStatus, String> {
        install_cli_at(&link_path()?, &own_exe()?)
    }

    pub(super) fn install_cli_at(link: &Path, own: &Path) -> Result<CliStatus, String> {
        if let Some(dir) = link.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        // Eine echte Datei namens `rui` gehört jemand anderem.
        if link.exists() && !link.is_symlink() {
            return Err(format!("{} exists and is not a link", link.display()));
        }
        remove_link(link)?;
        std::os::unix::fs::symlink(own, link).map_err(|e| format!("{}: {e}", link.display()))?;
        cli_status_for(link, own)
    }

    pub fn uninstall_cli() -> Result<CliStatus, String> {
        let link = link_path()?;
        if link.is_symlink() {
            remove_link(&link)?;
        }
        cli_status()
    }

    /// Auch ein toter Link (`exists()` meldet ihn als abwesend) muss weg.
    fn remove_link(link: &Path) -> Result<(), String> {
        if link.is_symlink() {
            fs::remove_file(link).map_err(|e| format!("{}: {e}", link.display()))?;
        }
        Ok(())
    }
}

#[cfg(unix)]
pub use unix::{cli_status, install_cli, uninstall_cli};

/// macOS: Läuft Rui als App aus einem Programme-Ordner und gibt es noch
/// keinen Befehl `rui`, legt der allererste Start ihn an – das Gegenstück
/// zum Installer auf den anderen Plattformen (eine Mac-App zieht man nur
/// in den Ordner). Liefert den neuen Link.
///
/// `first_start`: Rui lief auf diesem Gerät noch nie. Wer den Befehl
/// später entfernt, bekommt ihn so nicht ungefragt zurück.
#[cfg(target_os = "macos")]
pub fn auto_install_cli(first_start: bool) -> Option<PathBuf> {
    let exe = own_exe().ok()?;
    let link = unix::link_path().ok()?;
    if !first_start || !in_applications(&exe) || link.exists() || link.is_symlink() {
        return None;
    }
    unix::install_cli_at(&link, &exe).ok().map(|s| s.location)
}

/// `…/Applications/Rui.app/Contents/MacOS/rui`, nicht aus einem DMG oder
/// einer von macOS verschobenen Kopie (App Translocation).
#[cfg(target_os = "macos")]
fn in_applications(exe: &Path) -> bool {
    let text = exe.to_string_lossy();
    text.contains("/Applications/") && text.contains(".app/Contents/MacOS/")
        && !text.contains("/AppTranslocation/")
}

// ---------------------------------------------------------------- Linux

/// MIME-Typen, unter denen Rui im „Öffnen mit“ erscheint. Nicht `text/html`
/// oder SVG: Die gehören dem Browser.
pub const MIME_TYPES: &[&str] = &[
    "text/plain",
    "text/markdown",
    "text/x-markdown",
    "text/csv",
    "text/tab-separated-values",
    "text/x-log",
    "application/x-shellscript",
    "text/x-shellscript",
    "application/x-powershell",
    "text/x-python",
    "text/rust",
    "text/x-csharp",
    "text/x-go",
    "text/x-sql",
    "text/x-diff",
    "text/x-patch",
    "application/json",
    "application/x-yaml",
    "application/yaml",
    "application/toml",
    "application/xml",
    "text/xml",
    "text/x-ini",
    "text/x-makefile",
];

/// Der Starter-Eintrag. `Exec` mit `%F`: mehrere markierte Dateien kommen
/// in **einem** Aufruf an. `StartupWMClass` ist der Binary-Name, so ordnet
/// das Dock das Fenster dem Eintrag zu.
pub fn desktop_entry(exec: &Path) -> String {
    let wm_class = exec
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "rui".into());
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Rui\n\
         GenericName=Text Editor\n\
         Comment=A fast, simple text editor\n\
         Exec=\"{}\" %F\n\
         Icon=rui\n\
         Terminal=false\n\
         Categories=Utility;TextEditor;\n\
         Keywords=text;editor;notes;markdown;powershell;\n\
         MimeType={};\n\
         StartupNotify=true\n\
         StartupWMClass={wm_class}\n",
        exec.display(),
        MIME_TYPES.join(";")
    )
}

#[cfg(all(unix, not(target_os = "macos")))]
mod linux {
    use super::*;
    use std::fs;

    /// Ruis Icon fürs Icon-Theme (256 px).
    const ICON: &[u8] = include_bytes!("../../packaging/icons/256x256.png");

    fn data_home() -> Result<PathBuf, String> {
        match std::env::var_os("XDG_DATA_HOME") {
            Some(v) if !v.is_empty() => Ok(PathBuf::from(v)),
            _ => Ok(unix::home()?.join(".local/share")),
        }
    }

    pub fn desktop_file() -> Result<PathBuf, String> {
        Ok(data_home()?.join("applications/rui.desktop"))
    }

    pub fn desktop_registered() -> bool {
        desktop_file().is_ok_and(|p| p.is_file())
    }

    /// Schreibt `rui.desktop` und das Icon. Rui steht damit unter „Öffnen
    /// mit“; Standard wird es erst, wenn der Benutzer es wählt.
    pub fn register_desktop() -> Result<PathBuf, String> {
        let path = desktop_file()?;
        let dir = path.parent().unwrap_or(Path::new("."));
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        fs::write(&path, desktop_entry(&own_exe()?))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let icon_dir = data_home()?.join("icons/hicolor/256x256/apps");
        if fs::create_dir_all(&icon_dir).is_ok() {
            let _ = fs::write(icon_dir.join("rui.png"), ICON);
        }
        refresh(dir);
        Ok(path)
    }

    pub fn unregister_desktop() -> Result<(), String> {
        let path = desktop_file()?;
        if path.exists() {
            fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            refresh(path.parent().unwrap_or(Path::new(".")));
        }
        Ok(())
    }

    /// Sonst sieht der Dateimanager die Änderung erst nach dem Neuanmelden.
    fn refresh(dir: &Path) {
        let _ = std::process::Command::new("update-desktop-database")
            .arg(dir)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
pub use linux::{desktop_file, desktop_registered, register_desktop, unregister_desktop};

// --------------------------------------------------------------- Windows

#[cfg(windows)]
mod windows {
    use super::*;
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_EXPAND_SZ};

    fn exe_folder() -> Result<PathBuf, String> {
        own_exe()?
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| "no folder".to_string())
    }

    /// Einträge ohne leere (ein `PATH` auf `;` ist verbreitet).
    pub(super) fn split_path(value: &str) -> Vec<String> {
        value
            .split(';')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_string)
            .collect()
    }

    /// Wie Windows vergleicht: Gross/klein und Schlusstrenner egal.
    pub(super) fn same_folder(a: &str, b: &str) -> bool {
        let norm = |p: &str| {
            p.trim_end_matches(['\\', '/'])
                .to_lowercase()
                .replace('/', "\\")
        };
        norm(a) == norm(b)
    }

    /// Nur Einträge mit einer `rui.exe` räumt Rui wieder weg.
    fn holds_rui(folder: &str) -> bool {
        let expanded = expand(folder);
        Path::new(&expanded).join("rui.exe").is_file()
    }

    /// `%LOCALAPPDATA%\Programs\Rui` → ausgeschrieben, zum Prüfen.
    fn expand(value: &str) -> String {
        let mut out = String::new();
        let mut rest = value;
        while let Some(start) = rest.find('%') {
            out.push_str(&rest[..start]);
            let after = &rest[start + 1..];
            match after.find('%') {
                Some(end) => {
                    let name = &after[..end];
                    match std::env::var(name) {
                        Ok(v) => out.push_str(&v),
                        Err(_) => {
                            out.push('%');
                            out.push_str(name);
                            out.push('%');
                        }
                    }
                    rest = &after[end + 1..];
                }
                None => {
                    out.push_str(&rest[start..]);
                    rest = "";
                }
            }
        }
        out.push_str(rest);
        out
    }

    fn read_user_path() -> Result<String, String> {
        let env = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags("Environment", KEY_READ)
            .map_err(|e| e.to_string())?;
        Ok(env.get_value::<String, _>("Path").unwrap_or_default())
    }

    /// Als `REG_EXPAND_SZ` zurück: Fremde Einträge mit `%USERPROFILE%`
    /// müssen auflösbar bleiben.
    fn write_user_path(value: &str) -> Result<(), String> {
        let env = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags("Environment", KEY_WRITE)
            .map_err(|e| e.to_string())?;
        let mut bytes = Vec::with_capacity(value.len() * 2 + 2);
        for unit in value.encode_utf16().chain(std::iter::once(0)) {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        env.set_raw_value(
            "Path",
            &winreg::RegValue {
                bytes: bytes.into(),
                vtype: REG_EXPAND_SZ,
            },
        )
        .map_err(|e| e.to_string())?;
        broadcast_change();
        Ok(())
    }

    /// Neue Programme (z. B. ein neues Terminal) sehen den `PATH` sofort.
    fn broadcast_change() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
        };
        let name: Vec<u16> = "Environment\0".encode_utf16().collect();
        unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                0,
                name.as_ptr() as isize,
                SMTO_ABORTIFHUNG,
                3000,
                std::ptr::null_mut(),
            );
        }
    }

    /// Steht der Ordner im System-`PATH` (MSI-Installation)?
    fn in_machine_path(folder: &str) -> bool {
        use winreg::enums::HKEY_LOCAL_MACHINE;
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(
                r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
                KEY_READ,
            )
            .and_then(|k| k.get_value::<String, _>("Path"))
            .map(|p| split_path(&p).iter().any(|e| same_folder(&expand(e), folder)))
            .unwrap_or(false)
    }

    pub fn cli_status() -> Result<CliStatus, String> {
        let folder = exe_folder()?.to_string_lossy().into_owned();
        let entries = split_path(&read_user_path()?);
        let installed = entries.iter().any(|e| same_folder(&expand(e), &folder))
            || in_machine_path(&folder);
        let other = entries
            .into_iter()
            .find(|e| !same_folder(&expand(e), &folder) && holds_rui(e))
            .map(PathBuf::from);
        Ok(CliStatus {
            location: PathBuf::from(folder),
            installed,
            other,
            in_path: installed,
        })
    }

    /// Trägt den Ordner der laufenden `rui.exe` in den Benutzer-`PATH` ein
    /// und nimmt ältere Rui-Ordner heraus.
    pub fn install_cli() -> Result<CliStatus, String> {
        let folder = exe_folder()?.to_string_lossy().into_owned();
        let mut entries: Vec<String> = split_path(&read_user_path()?)
            .into_iter()
            .filter(|e| !holds_rui(e) || same_folder(&expand(e), &folder))
            .collect();
        if !entries.iter().any(|e| same_folder(&expand(e), &folder)) {
            entries.push(folder);
        }
        write_user_path(&entries.join(";"))?;
        cli_status()
    }

    pub fn uninstall_cli() -> Result<CliStatus, String> {
        let entries: Vec<String> = split_path(&read_user_path()?)
            .into_iter()
            .filter(|e| !holds_rui(e))
            .collect();
        write_user_path(&entries.join(";"))?;
        cli_status()
    }

    /// Windows lässt kein Programm sich selbst zum Standard machen. Rui
    /// kürzt nur den Weg zu den Standard-Apps ab.
    pub fn open_default_apps() -> Result<(), String> {
        std::process::Command::new("explorer.exe")
            .arg("ms-settings:defaultapps")
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

#[cfg(windows)]
pub use windows::{cli_status, install_cli, open_default_apps, uninstall_cli};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_eintrag_ist_vollstaendig() {
        let text = desktop_entry(Path::new("/home/a/.local/share/rui/rui"));
        assert!(text.starts_with("[Desktop Entry]\n"));
        assert!(text.contains("Exec=\"/home/a/.local/share/rui/rui\" %F\n"));
        assert!(text.contains("MimeType=text/plain;"));
        assert!(text.contains("application/x-shellscript"));
        assert!(!text.contains("text/html"));
        assert!(text.contains("StartupWMClass=rui\n"));
        assert!(text.ends_with('\n'));
    }

    /// `install.sh` schreibt denselben Starter wie Rui selbst; sonst
    /// unterscheiden sich die Dateitypen je nach Installationsweg.
    #[test]
    fn install_sh_meldet_dieselben_dateitypen_an() {
        let script = include_str!("../../install.sh");
        let line = format!("MimeType={};", MIME_TYPES.join(";"));
        assert!(script.contains(&line), "install.sh: {line}");
        assert!(script.contains("Exec=\"$app_dir/rui\" %F"));
    }

    #[cfg(unix)]
    #[test]
    fn link_anlegen_ersetzen_und_fremde_datei_schonen() {
        let dir = tempfile::tempdir().unwrap();
        let alt = dir.path().join("alt-rui");
        let neu = dir.path().join("neu-rui");
        let link = dir.path().join("bin/rui");

        // Ein alter Link (z. B. auf eine verschobene App) wird ersetzt.
        std::fs::create_dir_all(dir.path().join("bin")).unwrap();
        std::os::unix::fs::symlink(&alt, &link).unwrap();
        let vorher = unix::cli_status_for(&link, &neu).unwrap();
        assert!(!vorher.installed);
        assert_eq!(vorher.other, Some(alt));
        let status = unix::install_cli_at(&link, &neu).unwrap();
        assert!(status.installed && status.other.is_none());
        assert_eq!(std::fs::read_link(&link).unwrap(), neu);

        // Eine echte Datei namens `rui` bleibt unangetastet.
        std::fs::remove_file(&link).unwrap();
        std::fs::write(&link, "#!/bin/sh\n").unwrap();
        assert!(unix::install_cli_at(&link, &neu).is_err());
        assert_eq!(std::fs::read_to_string(&link).unwrap(), "#!/bin/sh\n");
    }

    #[cfg(windows)]
    #[test]
    fn path_eintraege_wie_unter_windows() {
        assert!(windows::same_folder(r"C:\Programme\Rui", r"c:\programme\rui\"));
        assert!(!windows::same_folder(r"C:\Rui", r"C:\Rui2"));
        assert_eq!(
            windows::split_path(r"C:\a;;C:\b; ;"),
            vec![r"C:\a".to_string(), r"C:\b".to_string()]
        );
    }
}
