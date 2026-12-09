//! Grammatiken für das Highlighting.
//!
//! Die meisten bringt gpui-kit mit (Cargo-Features in `app/Cargo.toml`).
//! Rui ergänzt PowerShell (`tree-sitter-powershell`, MIT) und ersetzt die
//! Bash-Regeln durch lesbarere. Dazu kommen Namen, wie sie in
//! Markdown-Codeblöcken stehen (```` ```ps1 ````, ```` ```zsh ````).

use gpui_kit::component::highlighter::{GrammarConfig, LanguageRegistry};

const POWERSHELL_HIGHLIGHTS: &str = include_str!("../queries/powershell.scm");
const BASH_HIGHLIGHTS: &str = include_str!("../queries/bash.scm");

/// Zusätzliche Namen für Codeblöcke → Grammatik.
const ALIASES: &[(&str, &str)] = &[
    ("ps1", "powershell"),
    ("pwsh", "powershell"),
    ("posh", "powershell"),
    ("PowerShell", "powershell"),
    ("Powershell", "powershell"),
    ("zsh", "bash"),
    ("shell", "bash"),
    ("shellscript", "bash"),
    ("console", "bash"),
    ("ksh", "bash"),
    ("Bash", "bash"),
    ("c#", "csharp"),
    ("C#", "csharp"),
    ("ini", "toml"),
    ("xml", "html"),
    ("golang", "go"),
    ("jsonc", "json"),
];

pub fn powershell() -> GrammarConfig {
    GrammarConfig::new(
        "powershell",
        tree_sitter::Language::new(tree_sitter_powershell::LANGUAGE),
        vec![],
        POWERSHELL_HIGHLIGHTS,
        "",
        "",
    )
}

/// Registriert Ruis Grammatiken. Einmal beim Start, vor dem ersten Editor.
pub fn init() {
    let registry = LanguageRegistry::singleton();
    registry.register("powershell", &powershell());
    if let Some(bash) = registry.language("bash")
        && let Some(grammar) = bash.language
    {
        registry.register(
            "bash",
            &GrammarConfig::new("bash", grammar, vec![], BASH_HIGHLIGHTS, "", ""),
        );
    }
    for (alias, target) in ALIASES {
        if let Some(config) = registry.language(target) {
            registry.register(alias, &config);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Jede Sprache aus `rui_core::language` hat eine Grammatik (ausser Text),
    /// und alle Highlight-Abfragen kompilieren.
    #[test]
    fn alle_sprachen_haben_eine_gueltige_grammatik() {
        init();
        let registry = LanguageRegistry::singleton();
        for lang in rui_core::language::LANGUAGES {
            let config = registry
                .language(lang.id)
                .unwrap_or_else(|| panic!("{} ({}) fehlt", lang.name, lang.id));
            if lang.id == "text" {
                // Text und Sprachen ohne Grammatik (SQL).

                continue;
            }
            let grammar = config
                .language
                .unwrap_or_else(|| panic!("{} ohne Grammatik", lang.name));
            tree_sitter::Query::new(&grammar, &config.highlights)
                .unwrap_or_else(|e| panic!("{}: {e}", lang.name));
        }
        for (alias, _) in ALIASES {
            assert!(registry.language(alias).is_some(), "Alias {alias}");
        }
    }

    fn captures(lang: &str, source: &str) -> Vec<(String, String)> {
        init();
        let config = LanguageRegistry::singleton().language(lang).unwrap();
        let grammar = config.language.unwrap();
        let query = tree_sitter::Query::new(&grammar, &config.highlights).unwrap();
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&grammar).unwrap();
        let tree = parser.parse(source, None).unwrap();
        let mut cursor = tree_sitter::QueryCursor::new();
        let mut out = Vec::new();
        use tree_sitter::StreamingIterator as _;
        let mut it = cursor.captures(&query, tree.root_node(), source.as_bytes());
        while let Some((m, i)) = it.next() {
            let c = m.captures()[*i];
            out.push((
                source[c.node.byte_range()].to_string(),
                query.capture_names()[c.index as usize].to_string(),
            ));
        }
        out
    }

    fn has(caps: &[(String, String)], text: &str, name: &str) -> bool {
        caps.iter().any(|(t, n)| t == text && n == name)
    }

    #[test]
    fn powershell_ist_gut_lesbar() {
        let src = "# Kommentar\nparam([string]$Name)\nGet-ChildItem -Path $env:TEMP | Where-Object { $_.Length -gt 10 }\nif ($Name -eq 'x') { Write-Host \"Hoi $Name\" }\n";
        let caps = captures("powershell", src);
        assert!(has(&caps, "Get-ChildItem", "function"), "{caps:?}");
        assert!(has(&caps, "Where-Object", "function"), "{caps:?}");
        assert!(has(&caps, "-Path", "attribute"), "{caps:?}");
        assert!(has(&caps, "$Name", "variable.special"), "{caps:?}");
        assert!(has(&caps, "param", "keyword"), "{caps:?}");
        assert!(has(&caps, "if", "keyword"), "{caps:?}");
        assert!(has(&caps, "'x'", "string"), "{caps:?}");
        assert!(has(&caps, "# Kommentar", "comment"), "{caps:?}");
        assert!(
            caps.iter()
                .any(|(t, n)| t.contains("string") && n == "type"),
            "{caps:?}"
        );
    }

    #[test]
    fn bash_ist_gut_lesbar() {
        let src = "#!/usr/bin/env bash\n# Kommentar\nNAME=\"welt\"\nif [[ -n \"$NAME\" ]]; then\n  ls -la \"${HOME}\" | grep rc\nfi\n";
        let caps = captures("bash", src);
        assert!(has(&caps, "#!/usr/bin/env bash", "preproc"), "{caps:?}");
        assert!(has(&caps, "ls", "function"), "{caps:?}");
        assert!(has(&caps, "-la", "attribute"), "{caps:?}");
        assert!(has(&caps, "NAME", "variable.special"), "{caps:?}");
        assert!(has(&caps, "if", "keyword"), "{caps:?}");
    }
}
