; Rui: Bash-Highlighting. Grundlage: tree-sitter-bash (MIT), ergänzt um
; Variablen, Optionen und Shebang, damit Skripte nicht einfarbig wirken.
; Frühere Muster gewinnen bei Überschneidung.

((comment) @preproc
  (#match? @preproc "^#!"))
(comment) @comment

[
  (string)
  (raw_string)
  (ansi_c_string)
  (translated_string)
  (heredoc_body)
  (heredoc_start)
  (heredoc_end)
] @string

(function_definition name: (word) @function)
(command_name) @function

(variable_name) @variable.special
(special_variable_name) @variable.special
(simple_expansion) @variable.special
(expansion "${" @variable.special)
(expansion "}" @variable.special)

; Optionen wie -la, --force
(command
  argument: (word) @attribute
  (#match? @attribute "^-"))

(number) @number
(file_descriptor) @number
(test_operator) @operator
(regex) @string.regex

[
  "case" "do" "done" "elif" "else" "esac" "fi" "for" "function" "if" "in"
  "select" "then" "until" "while"
  "export" "declare" "local" "readonly" "typeset" "unset" "unsetenv"
] @keyword

[
  "$(" "$((" "`" "<(" ">("
] @punctuation.special

[
  "&&" "||" "|" "|&" ">" ">>" "<" "<<" "<<<" "<<-" "&>" "&>>" ">&" "<&" ">|"
  "=" "==" "!=" "=~" "+=" "!"
] @operator

[ "(" ")" "((" "))" "[" "]" "[[" "]]" "{" "}" ] @punctuation.bracket
[ ";" ";;" ";&" ";;&" "&" ] @punctuation.delimiter
