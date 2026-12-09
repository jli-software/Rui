//! Spracherkennung über Dateiname, Endung und Shebang.
//!
//! `id` ist der Name der Grammatik in gpui-kits `LanguageRegistry`
//! (bzw. Ruis eigene Registrierung, z. B. PowerShell). Sprachen ohne
//! Grammatik laufen als `text`: kein Highlighting, keine Störung.

use std::path::Path;

#[derive(Debug, PartialEq, Eq)]
pub struct Language {
    /// Grammatik-Name für das Highlighting.
    pub id: &'static str,
    /// Anzeigename in Statusleiste und Suche.
    pub name: &'static str,
    /// Endungen ohne Punkt, klein geschrieben.
    pub extensions: &'static [&'static str],
}

/// Reiner Text: kein Highlighting.
pub const PLAIN: Language = Language {
    id: "text",
    name: "Text",
    extensions: &[
        "txt", "text", "log", "out", "err", "trace", "csv", "tsv", "nfo",
    ],
};

/// Alle Sprachen. Die Reihenfolge ist die der Anzeige.
pub static LANGUAGES: &[Language] = &[
    PLAIN,
    Language {
        id: "markdown",
        name: "Markdown",
        extensions: &["md", "markdown", "mdown", "mkd", "mdx"],
    },
    Language {
        id: "powershell",
        name: "PowerShell",
        extensions: &["ps1", "psm1", "psd1"],
    },
    Language {
        id: "bash",
        name: "Shell",
        extensions: &["sh", "bash", "zsh", "ksh", "command"],
    },
    Language {
        id: "rust",
        name: "Rust",
        extensions: &["rs"],
    },
    Language {
        id: "go",
        name: "Go",
        extensions: &["go"],
    },
    Language {
        id: "python",
        name: "Python",
        extensions: &["py", "pyw", "pyi"],
    },
    Language {
        id: "json",
        name: "JSON",
        extensions: &["json", "jsonc", "json5", "webmanifest", "geojson"],
    },
    Language {
        id: "yaml",
        name: "YAML",
        extensions: &["yaml", "yml"],
    },
    Language {
        id: "toml",
        name: "TOML",
        extensions: &["toml"],
    },
    // INI hat keine eigene Grammatik; die von TOML liest Abschnitte,
    // Schlüssel und Kommentare von INI-Dateien ordentlich.
    Language {
        id: "toml",
        name: "INI",
        extensions: &["ini", "cfg", "conf", "properties", "env", "inf", "reg"],
    },
    Language {
        id: "csharp",
        name: "C#",
        extensions: &["cs", "csx"],
    },
    Language {
        id: "javascript",
        name: "JavaScript",
        extensions: &["js", "mjs", "cjs", "jsx"],
    },
    Language {
        id: "typescript",
        name: "TypeScript",
        extensions: &["ts", "mts", "cts", "tsx"],
    },
    // SQL ohne Highlighting: Die Grammatik allein kostete ~13 MB Binary.
    Language {
        id: "text",
        name: "SQL",
        extensions: &["sql"],
    },
    Language {
        id: "html",
        name: "HTML",
        extensions: &["html", "htm", "xhtml"],
    },
    // XML über die HTML-Grammatik: Tags, Attribute und Strings stimmen.
    Language {
        id: "html",
        name: "XML",
        extensions: &[
            "xml", "xaml", "csproj", "props", "targets", "config", "svg", "plist", "resx", "xsd",
            "admx", "adml",
        ],
    },
    Language {
        id: "diff",
        name: "Diff",
        extensions: &["diff", "patch"],
    },
    Language {
        id: "make",
        name: "Makefile",
        extensions: &["mk", "mak"],
    },
];

fn by_name(name: &str) -> &'static Language {
    LANGUAGES.iter().find(|l| l.name == name).unwrap_or(&PLAIN)
}

/// Dateien ohne aussagekräftige Endung, nach vollem Namen.
fn by_filename(file: &str) -> Option<&'static Language> {
    let name = match file {
        "Makefile" | "makefile" | "GNUmakefile" => "Makefile",
        ".bashrc" | ".bash_profile" | ".bash_login" | ".bash_logout" | ".bash_aliases"
        | ".profile" | ".zshrc" | ".zprofile" | ".zshenv" | ".zlogin" | ".zlogout" | ".kshrc"
        | ".xinitrc" | ".xprofile" | ".envrc" | "PKGBUILD" | "APKBUILD" => "Shell",
        "Cargo.lock" | "Pipfile" | "uv.lock" | "poetry.lock" => "TOML",
        ".gitconfig" | ".editorconfig" | ".npmrc" | ".gitmodules" | "desktop.ini" => "INI",
        "Microsoft.PowerShell_profile.ps1" | "profile.ps1" => "PowerShell",
        _ => return None,
    };
    Some(by_name(name))
}

/// Sprache aus dem Shebang (`#!/usr/bin/env bash`, `#!/bin/sh`, `#!/usr/bin/pwsh`).
pub fn from_shebang(first_line: &str) -> Option<&'static Language> {
    let rest = first_line.strip_prefix("#!")?.trim();
    let mut words = rest.split_whitespace();
    let mut program = words.next()?.rsplit('/').next()?;
    if program == "env" {
        // `env -S bash -e`: Optionen überspringen.
        program = words.find(|w| !w.starts_with('-'))?;
    }
    let program = program.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    let name = match program {
        "sh" | "bash" | "zsh" | "ksh" | "dash" | "ash" | "mksh" => "Shell",
        "pwsh" | "powershell" => "PowerShell",
        "python" | "pypy" => "Python",
        "node" | "deno" | "bun" => "JavaScript",
        "make" => "Makefile",
        _ => return None,
    };
    Some(by_name(name))
}

/// Erkennt die Sprache. Reihenfolge: voller Dateiname, Endung, Shebang.
/// `first_line` ist die erste Zeile des Inhalts (für den Shebang).
pub fn detect(path: Option<&Path>, first_line: &str) -> &'static Language {
    if let Some(file) = path.and_then(|p| p.file_name()).and_then(|f| f.to_str()) {
        if let Some(lang) = by_filename(file) {
            return lang;
        }
        if let Some((stem, ext)) = file.rsplit_once('.')
            && !stem.is_empty()
        {
            let ext = ext.to_ascii_lowercase();
            if let Some(lang) = LANGUAGES
                .iter()
                .find(|l| l.extensions.contains(&ext.as_str()))
            {
                return lang;
            }
        }
    }
    from_shebang(first_line).unwrap_or(&PLAIN)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(path: &str, first: &str) -> &'static str {
        detect(Some(Path::new(path)), first).name
    }

    #[test]
    fn nach_endung() {
        assert_eq!(name("/x/Deploy-App.ps1", ""), "PowerShell");
        assert_eq!(name("Modul.PSM1", ""), "PowerShell");
        assert_eq!(name("install.sh", ""), "Shell");
        assert_eq!(name("README.md", ""), "Markdown");
        assert_eq!(name("main.rs", ""), "Rust");
        assert_eq!(name("a.yml", ""), "YAML");
        assert_eq!(name("app.csproj", ""), "XML");
        assert_eq!(name("setup.ini", ""), "INI");
        assert_eq!(detect(Some(Path::new("setup.ini")), "").id, "toml");
        assert_eq!(name("notiz.txt", ""), "Text");
        assert_eq!(name("unbekannt.xyz", ""), "Text");
    }

    #[test]
    fn nach_dateiname() {
        assert_eq!(name("/home/j/.bashrc", ""), "Shell");
        assert_eq!(name(".zshrc", ""), "Shell");
        assert_eq!(name("PKGBUILD", ""), "Shell");
        assert_eq!(name("Makefile", ""), "Makefile");
        assert_eq!(name("Cargo.lock", ""), "TOML");
        // Ein Punkt am Anfang ist keine Endung.
        assert_eq!(name(".gitignore", ""), "Text");
    }

    #[test]
    fn nach_shebang() {
        assert_eq!(name("deploy", "#!/bin/bash"), "Shell");
        assert_eq!(name("deploy", "#!/usr/bin/env bash"), "Shell");
        assert_eq!(name("deploy", "#!/usr/bin/env -S bash -e"), "Shell");
        assert_eq!(name("tool", "#!/usr/bin/env python3"), "Python");
        assert_eq!(name("tool", "#!/usr/bin/python3.12"), "Python");
        assert_eq!(name("tool", "#!/usr/bin/env pwsh"), "PowerShell");
        assert_eq!(name("tool", "#!/usr/bin/perl"), "Text");
        assert_eq!(detect(None, "#!/bin/sh").name, "Shell");
        // Endung schlägt Shebang.
        assert_eq!(name("x.py", "#!/bin/bash"), "Python");
    }

    #[test]
    fn jede_endung_nur_einmal() {
        let mut seen = std::collections::HashSet::new();
        for lang in LANGUAGES {
            for ext in lang.extensions {
                assert!(seen.insert(*ext), "Endung {ext} doppelt");
                assert_eq!(*ext, ext.to_ascii_lowercase());
            }
        }
    }
}
