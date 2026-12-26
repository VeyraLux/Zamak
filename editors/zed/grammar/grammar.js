/**
 * @file Tree-sitter grammar for Zamak, used by the Zed extension.
 *
 * Blocks are delimited by indentation, as in Python. The external scanner in
 * `src/scanner.c` turns line breaks and indentation into `_newline`, `_indent`,
 * and `_dedent` tokens. Inside `( )`, `[ ]`, and `{ }` the grammar never asks for
 * those tokens, so line breaks there are ordinary whitespace, as in the compiler.
 */

/// <reference types="tree-sitter-cli/dsl" />
// @ts-check

const PREC = {
  catch: 1,
  lambda: 2,
  conditional: 3,
  // In `[x for x in xs if c]` the `if` filters; it doesn't start `xs if c else ...`.
  clause: 4,
  or: 10,
  and: 11,
  not: 12,
  compare: 13,
  range: 14,
  bitor: 15,
  bitxor: 16,
  bitand: 17,
  shift: 18,
  plus: 19,
  times: 20,
  unary: 21,
  power: 22,
  postfix: 30,
  // Types: `A!B` binds tighter than `fn(...) -> R`, so `fn(&string) -> i64!string`
  // returns `i64!string`.
  fn_type: 1,
  error_type: 2,
  optional_type: 3,
  reference_type: 4,
};

const commaSep1 = (rule) => seq(rule, repeat(seq(',', rule)), optional(','));
const commaSep = (rule) => optional(commaSep1(rule));
// Two or more, without parentheses: `a, b`.
const several = (rule) => seq(rule, repeat1(seq(',', rule)));

module.exports = grammar({
  name: 'zamak',

  word: ($) => $.identifier,

  externals: ($) => [$._newline, $._indent, $._dedent, $._same_line, $._error_sentinel],

  extras: ($) => [$.comment, /[\s\f\uFEFF\u2060\u200B]/],

  supertypes: ($) => [$._expression, $._type, $._pattern],

  conflicts: ($) => [
    [$._expression, $.type_identifier],
    [$._expression, $.scoped_type],
    [$.expression_statement, $._value_suite],
    [$.parameter, $.type_identifier],
  ],

  rules: {
    source_file: ($) => repeat($._statement),

    _statement: ($) => choice($._simple_statement, $._compound_statement),

    _simple_statement: ($) =>
      seq(
        choice(
          $.use_declaration,
          $.import_declaration,
          $.const_declaration,
          $.extern_function,
          $.extern_type,
          $.let_statement,
          $.assignment,
          $.augmented_assignment,
          $.del_statement,
          $.return_statement,
          $.fail_statement,
          $.assert_statement,
          $.break_statement,
          $.continue_statement,
          $.pass_statement,
          $.expression_statement,
        ),
        $._newline,
      ),

    _compound_statement: ($) =>
      choice(
        $.function_definition,
        $.decorated_definition,
        $.struct_definition,
        $.enum_definition,
        $.interface_definition,
        $.if_statement,
        $.while_statement,
        $.for_statement,
      ),

    // After a block header's `:`: one statement on the same line, or an indented block.
    _suite: ($) => choice(seq($._same_line, alias($._simple_statement, $.block)), seq($._indent, $.block)),

    block: ($) => seq(repeat($._statement), $._dedent),

    // ---------------------------------------------------------------- declarations

    use_declaration: ($) => seq('use', field('path', $.module_path)),

    import_declaration: ($) =>
      seq('import', field('module', $.identifier), repeat(seq(',', field('module', $.identifier)))),

    module_path: ($) => seq($.identifier, repeat(seq('/', $.identifier))),

    visibility: (_) => 'pub',

    const_declaration: ($) =>
      seq(
        optional($.visibility),
        'const',
        field('name', $.identifier),
        optional(seq(':', field('type', $._type))),
        '=',
        field('value', $._expression),
      ),

    extern_function: ($) =>
      seq(
        optional($.visibility),
        'extern',
        'fn',
        field('name', $.identifier),
        field('parameters', $.parameters),
        optional(seq('->', field('return_type', $._type))),
      ),

    extern_type: ($) =>
      seq(
        optional($.visibility),
        'extern',
        'type',
        field('name', $.identifier),
        ':',
        field('c_type', $.string),
        repeat(seq(',', $.extern_option)),
      ),

    extern_option: ($) => seq(field('name', $.identifier), '=', field('value', $._expression)),

    decorator: ($) => seq('@', field('name', $.identifier), $._newline),

    decorated_definition: ($) =>
      seq(repeat1($.decorator), field('definition', $.function_definition)),

    function_definition: ($) =>
      seq(
        optional($.visibility),
        'fn',
        field('name', $.identifier),
        optional(field('type_parameters', $.type_parameters)),
        field('parameters', $.parameters),
        optional(seq('->', field('return_type', $._type))),
        ':',
        field('body', $._suite),
      ),

    // A method in an interface: no body.
    function_signature: ($) =>
      seq(
        'fn',
        field('name', $.identifier),
        field('parameters', $.parameters),
        optional(seq('->', field('return_type', $._type))),
        $._newline,
      ),

    type_parameters: ($) => seq('[', commaSep1($.type_parameter), ']'),

    type_parameter: ($) =>
      seq(field('name', $.identifier), optional(seq(':', field('bound', $._type)))),

    parameters: ($) => seq('(', commaSep(choice($.self_parameter, $.parameter)), ')'),

    self_parameter: ($) => seq(optional(seq('&', optional('mut'))), $.self),

    parameter: ($) =>
      seq(
        field('name', $.identifier),
        optional(seq(':', field('type', $._type))),
        optional(seq('=', field('default', $._expression))),
      ),

    struct_definition: ($) =>
      seq(
        optional($.visibility),
        'struct',
        field('name', $.identifier),
        optional(field('type_parameters', $.type_parameters)),
        ':',
        field(
          'body',
          choice(
            seq($._same_line, choice(seq($.pass_statement, $._newline), $.field_declaration)),
            $.struct_body,
          ),
        ),
      ),

    // The text that describes a struct, an enum, or an interface. In a function it's an ordinary
    // expression_statement.
    _docstring: ($) => seq(field('docstring', choice($.string, $.raw_string)), $._newline),

    struct_body: ($) =>
      seq(
        $._indent,
        optional($._docstring),
        repeat(
          choice(
            $.field_declaration,
            $.function_definition,
            $.decorated_definition,
            seq($.pass_statement, $._newline),
          ),
        ),
        $._dedent,
      ),

    field_declaration: ($) =>
      seq(
        field('name', $.identifier),
        ':',
        field('type', $._type),
        optional(seq('=', field('default', $._expression))),
        $._newline,
      ),

    enum_definition: ($) =>
      seq(
        optional($.visibility),
        'enum',
        field('name', $.identifier),
        optional(field('type_parameters', $.type_parameters)),
        ':',
        field('body', $.enum_body),
      ),

    enum_body: ($) =>
      seq(
        $._indent,
        optional($._docstring),
        repeat(
          choice(
            $.enum_variant,
            $.function_definition,
            $.decorated_definition,
            seq($.pass_statement, $._newline),
          ),
        ),
        $._dedent,
      ),

    enum_variant: ($) =>
      seq(
        field('name', $.identifier),
        optional(seq('(', commaSep(choice($.variant_field, $._type)), ')')),
        $._newline,
      ),

    variant_field: ($) => seq(field('name', $.identifier), ':', field('type', $._type)),

    interface_definition: ($) =>
      seq(
        optional($.visibility),
        'interface',
        field('name', $.identifier),
        ':',
        field('body', $.interface_body),
      ),

    interface_body: ($) => 
      seq($._indent, optional($._docstring), repeat1($.function_signature), $._dedent),

    // ------------------------------------------------------------------ statements

    let_statement: ($) =>
      seq(
        'let',
        optional($.mutable),
        choice(
          seq(
            field('pattern', choice($.identifier, $.tuple_pattern)),
            optional(seq(':', field('type', $._type))),
            optional(seq('=', field('value', $._expression))),
          ),
          // `let a, b = f()`
          seq(field('pattern', $.pattern_list), '=', field('value', $._values)),
        ),
      ),

    pattern_list: ($) => several($.identifier),

    // `a, b`: a tuple without parentheses. Right: in `f(g() catch e: return 1, 2)` the comma
    // belongs to `return`, as in the compiler.
    expression_list: ($) => prec.right(several($._expression)),

    _values: ($) => prec.right(choice($._expression, $.expression_list)),

    mutable: (_) => 'mut',

    assignment: ($) => seq(field('left', $._values), '=', field('right', $._values)),

    augmented_assignment: ($) =>
      seq(
        field('left', $._expression),
        field(
          'operator',
          choice('+=', '-=', '*=', '/=', '//=', '%=', '**=', '&=', '|=', '^=', '<<=', '>>='),
        ),
        field('right', $._expression),
      ),

    del_statement: ($) => seq('del', $._expression, repeat(seq(',', $._expression))),

    return_statement: ($) => prec.right(seq('return', optional($._values))),

    fail_statement: ($) => seq('fail', $._expression),

    assert_statement: ($) =>
      seq('assert', field('condition', $._expression), optional(seq(',', field('message', $._expression)))),

    break_statement: (_) => 'break',
    continue_statement: (_) => 'continue',
    pass_statement: (_) => 'pass',

    expression_statement: ($) => $._expression,

    if_statement: ($) =>
      seq(
        'if',
        field('condition', $._expression),
        ':',
        field('consequence', $._suite),
        repeat(field('alternative', $.elif_clause)),
        optional(field('alternative', $.else_clause)),
      ),

    elif_clause: ($) =>
      seq('elif', field('condition', $._expression), ':', field('consequence', $._suite)),

    else_clause: ($) => seq('else', ':', field('body', $._suite)),

    while_statement: ($) =>
      seq(
        'while',
        field('condition', $._expression),
        ':',
        field('body', $._suite),
        optional(field('alternative', $.else_clause)),
      ),

    for_statement: ($) =>
      seq(
        'for',
        field('left', $.loop_variables),
        'in',
        field('right', choice($._expression, $.range)),
        ':',
        field('body', $._suite),
        optional(field('alternative', $.else_clause)),
      ),

    // `x`, `i, x`, `i, (name, age)`
    loop_variables: ($) => commaSep1(choice($.identifier, $.tuple_pattern)),

    // ----------------------------------------------------------------------- types

    _type: ($) =>
      choice(
        $.type_identifier,
        $.scoped_type,
        $.generic_type,
        $.list_type,
        $.map_type,
        $.set_type,
        $.tuple_type,
        $.reference_type,
        $.function_type,
        $.optional_type,
        $.error_type,
      ),

    type_identifier: ($) => $.identifier,

    scoped_type: ($) => seq(field('module', $.identifier), '.', field('name', $.type_identifier)),

    generic_type: ($) =>
      seq(choice($.type_identifier, $.scoped_type), '[', commaSep1($._type), ']'),

    list_type: ($) => seq('[', $._type, optional(seq(';', $.integer)), ']'),

    map_type: ($) => seq('{', field('key', $._type), ':', field('value', $._type), '}'),

    set_type: ($) => seq('{', $._type, '}'),

    tuple_type: ($) => seq('(', commaSep($._type), ')'),

    reference_type: ($) =>
      prec(PREC.reference_type, seq('&', optional($.mutable), $._type)),

    function_type: ($) =>
      prec.right(
        PREC.fn_type,
        seq(
          optional('kept'),
          'fn',
          '(',
          commaSep($._type),
          ')',
          optional(seq('->', field('return_type', $._type))),
        ),
      ),

    optional_type: ($) => prec.left(PREC.optional_type, seq(field('value', $._type), '|', $.none)),

    error_type: ($) =>
      choice(
        prec.left(PREC.error_type, seq(field('value', $._type), '!', field('error', $._type))),
        prec.left(PREC.error_type, seq('!', field('error', $._type))),
      ),

    // -------------------------------------------------------------------- patterns

    _pattern: ($) =>
      choice(
        $.identifier,
        $.variant_pattern,
        $.tuple_pattern,
        $.integer,
        $.negative_integer,
        $.float,
        $.string,
        $.raw_string,
        $.true,
        $.false,
        $.none,
      ),

    negative_integer: ($) => seq('-', choice($.integer, $.float)),

    // `Circle(r)`, `Shape.Circle(r)`, `Option.None`. A bare name such as `Empty` or `r` is an identifier.
    variant_pattern: ($) =>
      choice(
        seq(
          field('variant', choice($.identifier, $.scoped_identifier)),
          '(',
          commaSep($._pattern),
          ')',
        ),
        field('variant', $.scoped_identifier),
      ),

    scoped_identifier: ($) => seq($.identifier, repeat1(seq('.', $.identifier))),

    tuple_pattern: ($) => seq('(', commaSep($._pattern), ')'),

    or_pattern: ($) => seq($._pattern, repeat1(seq('|', $._pattern))),

    match_arm: ($) =>
      seq(field('pattern', choice($._pattern, $.or_pattern)), ':', field('body', $._suite)),

    // ----------------------------------------------------------------- expressions

    _expression: ($) =>
      choice(
        $.identifier,
        $.self,
        $.integer,
        $.float,
        $.string,
        $.raw_string,
        $.bytes,
        $.true,
        $.false,
        $.none,
        $.list,
        $.list_comprehension,
        $.dictionary,
        $.dictionary_comprehension,
        $.set,
        $.set_comprehension,
        $.tuple,
        $.parenthesized_expression,
        $.call,
        $.attribute,
        $.subscript,
        $.try_expression,
        $.unary_expression,
        $.borrow_expression,
        $.not_expression,
        $.binary_expression,
        $.comparison,
        $.boolean_operator,
        $.conditional_expression,
        $.if_expression,
        $.lambda,
        $.match_expression,
        $.catch_expression,
      ),

    identifier: (_) => /[A-Za-z_][A-Za-z0-9_]*/,
    self: (_) => 'self',
    true: (_) => choice('true', 'True'),
    false: (_) => choice('false', 'False'),
    none: (_) => 'None',

    integer: (_) => token(choice(/0[xX][0-9a-fA-F_]+/, /0[bB][01_]+/, /0[oO][0-7_]+/, /[0-9][0-9_]*/)),

    float: (_) =>
      token(
        choice(
          /[0-9][0-9_]*\.[0-9][0-9_]*([eE][+-]?[0-9]+)?/,
          /[0-9][0-9_]*[eE][+-]?[0-9]+/,
        ),
      ),

    comment: (_) => token(seq('#', /.*/)),

    // "..." and '...': escapes. f"..." also has `{{`, `}}`, and `{expression}`; rf"..." has no escapes.
    // Prefixes may be uppercase, as in Python.
    string: ($) =>
      choice(
        plain($, '"', $._double_content),
        plain($, "'", $._single_content),
        format($, choice('f"', 'F"'), '"', $._double_format, $.escape_sequence),
        format($, choice("f'", "F'"), "'", $._single_format, $.escape_sequence),
        format($, /([rR][fF]|[fF][rR])"/, '"', $._double_raw_format),
        format($, /([rR][fF]|[fF][rR])'/, "'", $._single_raw_format),
        // """...""" (may span multiple lines and contain `"`).
        $._triple_string,
      ),

    _triple_string: (_) => token(seq(optional(/[fF]|[rR][fF]|[fF][rR]/), triple())),

    _double_content: (_) => token.immediate(prec(2, /[^"\\\n]+/)),
    _single_content: (_) => token.immediate(prec(2, /[^'\\\n]+/)),
    _double_format: (_) => token.immediate(prec(2, /[^"\\{}\n]+/)),
    _single_format: (_) => token.immediate(prec(2, /[^'\\{}\n]+/)),
    // A backslash is only text, also right before `{x}`.
    _double_raw_format: (_) => token.immediate(prec(2, /([^"\\{}\n]|\\[^{}\n])+\\?|\\/)),
    _single_raw_format: (_) => token.immediate(prec(2, /([^'\\{}\n]|\\[^{}\n])+\\?|\\/)),

    escape_sequence: (_) =>
      token.immediate(
        prec(2, /\\(x[0-9a-fA-F]{2}|u[0-9a-fA-F]{4}|U[0-9a-fA-F]{8}|[^xuU\n])/),
      ),

    brace_escape: (_) => token.immediate(prec(3, choice('{{', '}}'))),

    interpolation: ($) =>
      seq(
        token.immediate('{'),
        field('expression', $._expression),
        optional(field('format', $.format_spec)),
        '}',
      ),

    // Python's format spec. prec(2) keeps `#` in `{n:#x}` from starting a comment, as in string_content.
    format_spec: (_) => seq(':', token.immediate(prec(2, /[^{}"\n]*/))),

    // r"..." and r"""...""": no escapes, no interpolation.
    raw_string: (_) =>
      token(
        seq(
          /[rR]/,
          choice(triple(), /"([^"\\\n]|\\[^\n])*"/, /'([^'\\\n]|\\[^\n])*'/),
        ),
      ),

    // b"..." and b"""...""": ASCII and escapes, no interpolation. rb"..." has no escapes.
    bytes: ($) =>
      choice(
        token(seq(/[bB]|[rR][bB]|[bB][rR]/, triple())),
        token(seq(/[rR][bB]|[bB][rR]/, choice(/"([^"\\\n]|\\[^\n])*"/, /'([^'\\\n]|\\[^\n])*'/))),
        plain($, choice('b"', 'B"'), $._double_content, '"'),
        plain($, choice("b'", "B'"), $._single_content, "'"),
      ),

    list: ($) => seq('[', commaSep(choice($._expression, $.list_splat)), ']'),

    dictionary: ($) => seq('{', commaSep(choice($.pair, $.dictionary_splat)), '}'),

    pair: ($) => seq(field('key', $._expression), ':', field('value', $._expression)),

    set: ($) => seq('{', commaSep1(choice($._expression, $.list_splat)), '}'),

    // `[*xs, 1]`, `{**defaults, "k": 1}`, `print(*xs)`
    list_splat: ($) => seq('*', $._expression),

    dictionary_splat: ($) => seq('**', $._expression),

    // `[x * x for x in xs if x > 1]`, `{x for x in xs}`, `{k: v for k, v in pairs}`
    list_comprehension: ($) => seq('[', field('body', $._expression), $._clauses, ']'),

    set_comprehension: ($) => seq('{', field('body', $._expression), $._clauses, '}'),

    dictionary_comprehension: ($) => seq('{', field('body', $.pair), $._clauses, '}'),

    // The argument of `sum(x * x for x in xs)`.
    generator_expression: ($) => seq(field('body', $._expression), $._clauses),

    _clauses: ($) => seq($.for_in_clause, repeat(choice($.for_in_clause, $.if_clause))),

    for_in_clause: ($) =>
      prec(
        PREC.clause,
        seq(
          'for',
          field('left', $.loop_variables),
          'in',
          field('right', choice($._expression, $.range)),
        ),
      ),

    if_clause: ($) => prec(PREC.clause, seq('if', field('condition', $._expression))),

    tuple: ($) =>
      seq('(', choice(seq($._expression, ','), seq($._expression, repeat1(seq(',', $._expression)), optional(','))), ')'),

    parenthesized_expression: ($) =>
      seq('(', choice($._expression, $.generator_expression), ')'),

    type_arguments: ($) => prec.dynamic(1, seq('[', commaSep1($._type), ']')),

    call: ($) =>
      prec(
        PREC.postfix,
        seq(
          field('function', $._expression),
          optional(field('type_arguments', $.type_arguments)),
          field('arguments', $.arguments),
        ),
      ),

    arguments: ($) =>
      seq(
        '(',
        commaSep(choice($._expression, $.generator_expression, $.list_splat, $.keyword_argument)),
        ')',
      ),

    // `name=value`, or `name: value` in a struct literal such as `Point(x: 1, y: 2)`.
    keyword_argument: ($) =>
      seq(field('name', $.identifier), choice('=', ':'), field('value', $._expression)),

    attribute: ($) =>
      prec(
        PREC.postfix,
        seq(field('object', $._expression), '.', field('attribute', choice($.identifier, $.integer))),
      ),

    subscript: ($) =>
      prec(
        PREC.postfix,
        seq(field('value', $._expression), '[', choice($.slice, commaSep1($._expression)), ']'),
      ),

    // `a:b`, `::-1`
    slice: ($) =>
      seq(
        optional($._expression),
        ':',
        optional($._expression),
        optional(seq(':', optional($._expression))),
      ),

    _fallible: ($) => choice($.call, $.parenthesized_expression, $.try_expression),

    try_expression: ($) => prec(PREC.postfix, seq($._fallible, '?')),

    unary_expression: ($) =>
      prec(PREC.unary, seq(field('operator', choice('-', '~')), field('argument', $._expression))),

    borrow_expression: ($) =>
      prec(PREC.unary, seq('&', optional($.mutable), field('argument', $._expression))),

    not_expression: ($) => prec(PREC.not, seq('not', field('argument', $._expression))),

    binary_expression: ($) => {
      const table = [
        [prec.left, PREC.bitor, '|'],
        [prec.left, PREC.bitxor, '^'],
        [prec.left, PREC.bitand, '&'],
        [prec.left, PREC.shift, choice('<<', '>>')],
        [prec.left, PREC.plus, choice('+', '-')],
        [prec.left, PREC.times, choice('*', '/', '//', '%')],
        [prec.right, PREC.power, '**'],
      ];
      return choice(
        ...table.map(([fn, p, operator]) =>
          // @ts-ignore
          fn(p, seq(field('left', $._expression), field('operator', operator), field('right', $._expression))),
        ),
      );
    },

    comparison: ($) =>
      choice(
        prec.left(
          PREC.compare,
          seq(
            field('left', $._expression),
            field('operator', choice('==', '!=', '<', '<=', '>', '>=', 'in', alias(seq('not', 'in'), 'not in'))),
            field('right', $._expression),
          ),
        ),
        // Only None follows `is`.
        prec.left(
          PREC.compare,
          seq(
            field('left', $._expression),
            field('operator', choice('is', alias(seq('is', 'not'), 'is not'))),
            field('right', $.none),
          ),
        ),
      ),

    boolean_operator: ($) =>
      choice(
        prec.left(PREC.and, seq(field('left', $._expression), field('operator', 'and'), field('right', $._expression))),
        prec.left(PREC.or, seq(field('left', $._expression), field('operator', 'or'), field('right', $._expression))),
      ),

    range: ($) => prec.left(PREC.range, seq(field('start', $._expression), '..', field('end', $._expression))),

    // a if c else b
    conditional_expression: ($) =>
      prec.right(PREC.conditional, seq($._expression, 'if', $._expression, 'else', $._expression)),

    _value_suite: ($) =>
      choice(
        seq($._same_line, $._expression),
        seq($._indent, $._expression, $._newline, $._dedent),
      ),

    // if c: a elif d: b else: e
    if_expression: ($) =>
      prec.dynamic(
        -1,
        prec.right(
          PREC.conditional,
          seq(
            'if',
            field('condition', $._expression),
            ':',
            field('consequence', $._value_suite),
            repeat(seq(optional($._newline), 'elif', $._expression, ':', $._value_suite)),
            optional($._newline),
            'else',
            ':',
            field('alternative', $._value_suite),
          ),
        ),
      ),

    // fn(x: i64) -> i64: x * 2
    lambda: ($) =>
      prec.right(
        PREC.lambda,
        seq(
          'fn',
          field('parameters', $.parameters),
          optional(seq('->', field('return_type', $._type))),
          ':',
          field('body', choice($._expression, $.fail_statement)),
        ),
      ),

    match_expression: ($) =>
      seq(
        'match',
        field('value', $._expression),
        ':',
        field('body', $.match_body),
      ),

    match_body: ($) => seq($._indent, repeat1($.match_arm), $._dedent),

    // f() catch e: value      — or an indented block after the `:`.
    catch_expression: ($) =>
      prec.right(
        PREC.catch,
        seq(
          field('value', $._fallible),
          'catch',
          field('error', $.identifier),
          ':',
          field(
            'handler',
            choice(
              seq(
                $._same_line,
                choice(
                  $._expression,
                  $.fail_statement,
                  $.return_statement,
                  $.break_statement,
                  $.continue_statement,
                ),
              ),
              seq($._indent, $.block),
            ),
          ),
        ),
      ),
  },
});

/** A one-line string whose braces are plain text. */
function plain($, open, content, close = open) {
  return seq(
    open,
    repeat(choice(alias(content, $.string_content), $.escape_sequence)),
    token.immediate(close),
  );
}

/** A one-line string that interpolates `{expression}`. */
function format($, open, close, content, ...escapes) {
  return seq(
    open,
    repeat(
      choice(alias(content, $.string_content), ...escapes, $.brace_escape, $.interpolation),
    ),
    token.immediate(close),
  );
}

/** The quotes and text of a triple-quoted string. */
function triple() {
  return choice(
    seq('"""', repeat(choice(/[^"\\]/, /\\[\s\S]/, /"[^"\\]/, /""[^"\\]/, /""?\\[\s\S]/)), '"""'),
    seq("\'\'\'", repeat(choice(/[^'\\]/, /\\[\s\S]/, /'[^'\\]/, /''[^'\\]/, /''?\\[\s\S]/)), "\'\'\'"),
  );
}
