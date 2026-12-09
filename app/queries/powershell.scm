; Rui: PowerShell-Highlighting. Grundlage: tree-sitter-powershell
; (Airbus CERT, MIT), umgebaut für Lesbarkeit wie in Rui 0.6.x:
; Cmdlets als Funktionen, Parameter (-Name) und Variablen ($x) mit eigener
; Farbe, Typen ([string]) und Operatoren (-eq) klar abgesetzt.
; Frühere Muster gewinnen bei Überschneidung.

((comment) @preproc
  (#match? @preproc "^#(!|requires)"))
(comment) @comment

[
  (string_literal)
  (expandable_here_string_literal)
] @string

(sub_expression) @embedded

(variable) @variable.special
(braced_variable) @variable.special

(command
  command_name: (command_name) @function)
(function_statement
  (function_name) @function)
(invokation_expression
  (member_name) @function)
(member_access
  (member_name) @property)

(command_parameter) @attribute

(type_literal) @type
(type_spec) @type
(attribute_name) @type

(class_statement (simple_name) @type)
(enum_statement (simple_name) @type)

(integer_literal) @number
(real_literal) @number

(comparison_operator) @operator
(format_operator) @operator
(assignement_operator) @operator
(command_invokation_operator) @operator
(file_redirection_operator) @operator
(merging_redirection_operator) @operator

[
  "param" "dynamicparam" "begin" "process" "end" "if" "elseif" "else"
  "switch" "foreach" "for" "while" "do" "until" "function" "filter"
  "workflow" "break" "continue" "throw" "return" "exit" "trap" "try"
  "catch" "finally" "data" "in" "inlinescript" "parallel" "sequence"
] @keyword

[
  "-as" "-is" "-isnot" "-join" "-split" "-isplit" "-csplit"
  "-and" "-or" "-xor" "-not" "-band" "-bor" "-bxor" "-shl" "-shr"
  "+" "-" "*" "/" "%" ".." "!" "|"
] @operator

[ "(" ")" "{" "}" "[" "]" "@(" "@{" "$(" ] @punctuation.bracket
[ ";" "," "." "::" ] @punctuation.delimiter
