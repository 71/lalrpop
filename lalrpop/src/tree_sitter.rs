use std::{collections::HashMap, fmt::Write};

use itertools::Itertools;
use string_cache::DefaultAtom as Atom;

use crate::{
    build::{report_error, report_parse_error},
    file_text::FileText,
    grammar::{
        parse_tree::{
            Alternative, ExprSymbol, GrammarItem, MatchItem, MatchMapping, NonterminalData,
            RepeatOp, Symbol, SymbolKind,
        },
        pattern::PatternKind,
        repr::{TerminalLiteral, TerminalString},
    },
    normalize, parser,
    session::Session,
};

/// Converts the [`Grammar`] stored in the given file to a [Tree-Sitter `grammar.json` file](
/// https://github.com/tree-sitter/tree-sitter/blob/eacb95c85da15005f091729f3225609d0db67963/crates/generate/src/dsl.js).
pub fn generate_tree_sitter(
    lalrpop_file: &std::path::Path,
    grammar_name: Option<&str>,
) -> std::io::Result<String> {
    let session = &Session::new();
    let file_text = &FileText::from_path(lalrpop_file.to_owned())?;

    // Parse and lower grammar.
    let grammar = parser::parse_grammar(file_text.text())
        .map_err(|error| report_parse_error(file_text, error, report_error))?;

    let grammar = normalize::lower_pt(
        session, grammar, /*validate= */ true, /* expand_macros_only= */ true,
    )
    .map_err(|error| report_error(file_text, error.span, &error.message))?;

    // If we use an external tokenizer, we must create the corresponding mapping.
    let mut aliases = HashMap::<TerminalString, Rule>::new();

    let externals = grammar
        .extern_token()
        .and_then(|extern_token| extern_token.enum_token.as_ref())
        .map(|enum_token| {
            enum_token
                .conversions
                .iter()
                .map(|conversion| {
                    let alias = if let TerminalString::Bare(atom) = &conversion.from {
                        atom.clone()
                    } else {
                        let id = match &conversion.to.kind {
                            PatternKind::Path(path) | PatternKind::Enum(path, _) => {
                                path.ids.last().cloned().unwrap()
                            }

                            PatternKind::Struct(..)
                            | PatternKind::Tuple(..)
                            | PatternKind::TupleStruct(..)
                            | PatternKind::Usize(..)
                            | PatternKind::Underscore
                            | PatternKind::DotDot
                            | PatternKind::Choose(..)
                            | PatternKind::CharLiteral(..)
                            | PatternKind::String(..) => {
                                panic!("external tokens may only evaluate to paths or enums")
                            }
                        };

                        format!("_{id}").into()
                    };

                    aliases.insert(
                        conversion.from.clone(),
                        Rule::Symbol {
                            name: alias.clone(),
                        },
                    );

                    Rule::Symbol { name: alias }
                })
                .collect()
        });

    // Find "ignore patterns", which become "extras".
    let mut extras = Vec::new();

    for match_token in grammar.items.iter().filter_map(|x| x.as_match_token()) {
        for contents in &match_token.contents {
            // TODO: use `else` to emit `token(prec(n, "..."))`
            for item in &contents.items {
                match item {
                    MatchItem::CatchAll(_) | MatchItem::Unmapped(..) => {}

                    MatchItem::Mapped(symbol, MatchMapping::Terminal(terminal), _) => {
                        let rule = terminal_to_rule(terminal, &aliases);

                        aliases.insert(TerminalString::Literal(symbol.clone()), rule);
                    }

                    MatchItem::Mapped(symbol, MatchMapping::Skip, _) => {
                        extras.push(literal_to_rule(symbol));
                    }
                }
            }
        }
    }

    if extras.is_empty() && externals.is_none() {
        extras.push(Rule::Pattern {
            value: r"\s".into(),
            flags: None,
        });
    }

    // Tree-Sitter doesn't allow empty rules, so go through rules, finding those that match empty
    // strings to patch them later.
    let rules_by_name: HashMap<&Atom, &NonterminalData> = grammar
        .items
        .iter()
        .filter_map(|item| item.as_nonterminal().map(|t| (&t.name.0, t)))
        .collect();
    let mut rule_alternatives_matching_empty_string = HashMap::new();

    for name in rules_by_name.keys() {
        // Discard the value, what matters is adding the value to the cache.
        let _ = rule_matches_empty_string(
            name,
            &rules_by_name,
            &mut rule_alternatives_matching_empty_string,
        );
    }

    // Convert grammar to JSON.
    let mut rules = vec![];
    let converter = Converter {
        rule_alternatives_matching_empty_string,
        aliases,
    };

    for item in &grammar.items {
        match item {
            GrammarItem::Nonterminal(data) => {
                let name = rule_name(&data.name.0);

                if let Some(rule) = converter.to_non_empty_rule(data) {
                    rules.push((name.clone(), rule));
                }
            }
            GrammarItem::MatchToken(_) // TODO
            | GrammarItem::ExternToken(_) // TODO
            | GrammarItem::InternToken(_)
            | GrammarItem::Use(_) => {}
        }
    }

    // Dump JSON to a string.
    let mut json = String::new();

    Root {
        schema: SCHEMA,
        name: grammar_name
            .unwrap_or_else(|| lalrpop_file.file_stem().unwrap().to_str().unwrap())
            .into(),
        word: None,
        rules,
        extras: (!extras.is_empty()).then_some(extras),
        externals,
        supertypes: None,
    }
    .to_json(&mut json, Indent(0));

    Ok(json)
}

// -------------------------------------------------------------------------------------------------
// MARK: Empty strings

enum EmptyAlternatives<'a> {
    Computing,
    None,
    All(Vec<&'a Alternative>),
    Some(Vec<&'a Alternative>),
}

type RuleAlternativesMatchingEmptyString<'a> = HashMap<Atom, EmptyAlternatives<'a>>;

fn rule_matches_empty_string<'a>(
    name: &Atom,
    data_by_name: &HashMap<&Atom, &'a NonterminalData>,
    rule_alternatives_matching_empty_string: &mut RuleAlternativesMatchingEmptyString<'a>,
) -> bool {
    match rule_alternatives_matching_empty_string.entry(name.clone()) {
        std::collections::hash_map::Entry::Occupied(occupied_entry) => {
            return match occupied_entry.get() {
                EmptyAlternatives::All(_) | EmptyAlternatives::Some(_) => true,
                EmptyAlternatives::None => false,

                EmptyAlternatives::Computing => {
                    // We are recursively computing this value. Since this is happening outside of
                    // an optional or otherwise possibly empty symbol, then the recursive call
                    // cannot be empty, at least in this alternative.
                    false
                }
            };
        }
        std::collections::hash_map::Entry::Vacant(vacant_entry) => {
            // Make sure we don't recurse forever.
            vacant_entry.insert(EmptyAlternatives::Computing);
        }
    }

    let mut alternatives_matching_empty_string = Vec::new();
    let data = data_by_name[name];

    for alt in &data.alternatives {
        if expr_matches_empty_string(
            &alt.expr,
            data_by_name,
            rule_alternatives_matching_empty_string,
        ) {
            alternatives_matching_empty_string.push(alt);
        }
    }

    let result = !alternatives_matching_empty_string.is_empty();

    *rule_alternatives_matching_empty_string
        .get_mut(name)
        .unwrap() = if alternatives_matching_empty_string.is_empty() {
        EmptyAlternatives::None
    } else if alternatives_matching_empty_string.len() == data.alternatives.len() {
        EmptyAlternatives::All(alternatives_matching_empty_string)
    } else {
        EmptyAlternatives::Some(alternatives_matching_empty_string)
    };

    result
}

fn expr_matches_empty_string<'a>(
    expr: &ExprSymbol,
    data_by_name: &HashMap<&Atom, &'a NonterminalData>,
    rule_alternatives_matching_empty_string: &mut RuleAlternativesMatchingEmptyString<'a>,
) -> bool {
    expr.symbols.iter().all(|symbol| {
        symbol_matches_empty_string(
            symbol,
            data_by_name,
            rule_alternatives_matching_empty_string,
        )
    })
}

fn symbol_matches_empty_string<'a>(
    symbol: &Symbol,
    data_by_name: &HashMap<&Atom, &'a NonterminalData>,
    rule_alternatives_matching_empty_string: &mut RuleAlternativesMatchingEmptyString<'a>,
) -> bool {
    match &symbol.kind {
        SymbolKind::Expr(expr) => {
            expr_matches_empty_string(expr, data_by_name, rule_alternatives_matching_empty_string)
        }

        SymbolKind::Terminal(_) => false, // Assume that terminals don't match empty strings.

        SymbolKind::Nonterminal(name) => rule_matches_empty_string(
            &name.0,
            data_by_name,
            rule_alternatives_matching_empty_string,
        ),

        SymbolKind::Repeat(repeat) => match repeat.op {
            RepeatOp::Plus => symbol_matches_empty_string(
                &repeat.symbol,
                data_by_name,
                rule_alternatives_matching_empty_string,
            ),
            RepeatOp::Star | RepeatOp::Question => true,
        },

        SymbolKind::Choose(symbol) | SymbolKind::Name(_, symbol) | SymbolKind::Tuple(_, symbol) => {
            symbol_matches_empty_string(
                symbol,
                data_by_name,
                rule_alternatives_matching_empty_string,
            )
        }

        SymbolKind::Lookahead | SymbolKind::Lookbehind => true,

        SymbolKind::Macro(_) => panic!(),
        SymbolKind::AmbiguousId(_) => panic!(),
        SymbolKind::Error => panic!(),
    }
}

// -------------------------------------------------------------------------------------------------
// MARK: Rule conversion

struct Converter<'a> {
    rule_alternatives_matching_empty_string: RuleAlternativesMatchingEmptyString<'a>,
    aliases: HashMap<TerminalString, Rule>,
}

impl Converter<'_> {
    fn to_non_empty_rule(&self, data: &NonterminalData) -> Option<Rule> {
        let empty_alternatives = match &self.rule_alternatives_matching_empty_string[&data.name.0] {
            EmptyAlternatives::Computing => unreachable!(),
            EmptyAlternatives::None => &[],
            EmptyAlternatives::All(_) => return None,
            EmptyAlternatives::Some(alternatives) => alternatives.as_slice(),
        };

        let mut members = Vec::with_capacity(data.alternatives.len() - empty_alternatives.len());

        for alt in &data.alternatives {
            if empty_alternatives
                .iter()
                .any(|&empty_alt| std::ptr::eq(alt, empty_alt))
            {
                continue;
            }

            members.push(self.to_seq_rule(&alt.expr.symbols));
        }

        if members.len() == 1 {
            members.pop()
        } else {
            Some(Rule::Choice { members })
        }
    }

    fn to_seq_rule(&self, symbols: &[Symbol]) -> Rule {
        let mut members = Vec::with_capacity(symbols.len());

        for symbol in symbols {
            match self.to_rule(symbol) {
                // Flatten sequences.
                Rule::Seq { members: m } => members.extend(m),
                // @L and @R expand to empty sequences; filter them out.
                Rule::Field { name: _, content } if matches!(&*content, Rule::Seq { members } if members.is_empty()) =>
                    {}
                other => members.push(other),
            }
        }

        if members.len() == 1 {
            members.pop().unwrap()
        } else {
            Rule::Seq { members }
        }
    }

    fn to_rule_ref(&self, name: &Atom) -> Rule {
        let (empty_alternatives, all_are_empty) =
            match &self.rule_alternatives_matching_empty_string[name] {
                EmptyAlternatives::Computing => unreachable!(),
                EmptyAlternatives::None => {
                    return Rule::Symbol {
                        name: rule_name(name),
                    };
                }
                EmptyAlternatives::All(alternatives) => (alternatives, true),
                EmptyAlternatives::Some(alternatives) => (alternatives, false),
            };

        if all_are_empty && empty_alternatives.len() == 1 {
            // Simply inline the first alternative.
            return self.to_seq_rule(&empty_alternatives[0].expr.symbols);
        }

        let mut members =
            Vec::with_capacity(empty_alternatives.len() + usize::from(!all_are_empty));

        if !all_are_empty {
            members.push(Rule::Symbol {
                name: rule_name(name),
            });
        }

        for empty_alt in empty_alternatives {
            members.push(self.to_seq_rule(&empty_alt.expr.symbols));
        }

        Rule::Choice { members }
    }

    fn to_rule(&self, symbol: &Symbol) -> Rule {
        match &symbol.kind {
            SymbolKind::Nonterminal(v) => self.to_rule_ref(&v.0),

            SymbolKind::Terminal(terminal) => terminal_to_rule(terminal, &self.aliases),

            SymbolKind::Expr(expr) => self.to_seq_rule(&expr.symbols),

            SymbolKind::Repeat(repeat) => {
                let rule = self.to_rule(&repeat.symbol);

                match repeat.op {
                    RepeatOp::Star => Rule::Repeat {
                        content: Box::new(rule),
                    },
                    RepeatOp::Plus => Rule::Repeat1 {
                        content: Box::new(rule),
                    },
                    RepeatOp::Question => Rule::Choice {
                        members: vec![rule, Rule::Blank {}],
                    },
                }
            }

            SymbolKind::Choose(symbol) | SymbolKind::Tuple(_, symbol) => self.to_rule(symbol),

            SymbolKind::Name(name, symbol) => Rule::Field {
                name: name.name.clone(),
                content: Box::new(self.to_rule(symbol)),
            },

            SymbolKind::Lookahead | SymbolKind::Lookbehind => todo!(),

            SymbolKind::Macro(_) => panic!(),
            SymbolKind::AmbiguousId(_) => panic!(),
            SymbolKind::Error => panic!(),
        }
    }
}

fn terminal_to_rule(terminal: &TerminalString, aliases: &HashMap<TerminalString, Rule>) -> Rule {
    if let Some(alias) = aliases.get(terminal) {
        return alias.clone();
    }

    match terminal {
        TerminalString::Literal(literal) => literal_to_rule(literal),
        TerminalString::Bare(atom) => Rule::Symbol {
            name: rule_name(atom),
        },
        TerminalString::Error => panic!(),
    }
}

fn literal_to_rule(literal: &TerminalLiteral) -> Rule {
    match literal {
        TerminalLiteral::Quoted(atom) => Rule::String {
            value: atom.clone(),
        },
        TerminalLiteral::Regex(atom) => Rule::Pattern {
            value: atom.clone(),
            flags: None,
        },
    }
}

fn rule_name(name: &Atom) -> Atom {
    let is_bad = |c: char| !c.is_ascii_alphanumeric() && c != '_';

    if !name.contains(is_bad) {
        return name.clone();
    }

    let mut s = String::with_capacity(name.len() + 1);
    s.push('_');

    for (is_bad, chars) in &name.chars().chunk_by(|c| is_bad(*c)) {
        if is_bad {
            if s.len() > 1 {
                s.push('_');
            }
        } else {
            for ch in chars {
                s.push(ch);
            }
        }
    }

    if s.ends_with('_') {
        s.pop();
    }

    s.into()
}

#[derive(Clone, Copy)]
struct Indent(u8);

impl Indent {
    fn len(self) -> usize {
        (self.0 + 1).into()
    }

    fn to_str(self) -> &'static str {
        const WS: &str = "\n                                                                                                                        ";

        &WS[..self.len()]
    }
}

impl std::fmt::Display for Indent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.to_str())
    }
}

// -------------------------------------------------------------------------------------------------
// MARK: grammar.json types

trait ToJson {
    fn to_json(&self, out: &mut String, indent: Indent);

    fn skip(&self) -> bool {
        false
    }
}

impl<T: ToJson> ToJson for Option<T> {
    fn to_json(&self, out: &mut String, indent: Indent) {
        self.as_ref().unwrap().to_json(out, indent);
    }

    fn skip(&self) -> bool {
        self.is_none()
    }
}

impl ToJson for Atom {
    fn to_json(&self, out: &mut String, _: Indent) {
        out.reserve(self.len() + 2);
        out.push('"');

        for c in self.escape_debug() {
            out.push(c);
        }

        out.push('"');
    }
}

impl ToJson for bool {
    fn to_json(&self, out: &mut String, _: Indent) {
        out.push_str(if *self { "true" } else { "false" });
    }
}

impl<T: ToJson> ToJson for Box<T> {
    fn to_json(&self, out: &mut String, indent: Indent) {
        T::to_json(&**self, out, indent);
    }
}

impl ToJson for u32 {
    fn to_json(&self, out: &mut String, _: Indent) {
        write!(out, "{self}").unwrap();
    }
}

impl<T: ToJson> ToJson for Vec<T> {
    fn to_json(&self, out: &mut String, mut indent: Indent) {
        if self.is_empty() {
            out.push_str("[]");
            return;
        }

        out.reserve(indent.len() + 2);
        out.push('[');

        indent.0 += 2;

        for (i, v) in self.iter().enumerate() {
            out.push_str(indent.to_str());

            v.to_json(out, indent);

            if i != self.len() - 1 {
                out.push(',');
            }
        }

        indent.0 -= 2;

        out.push_str(indent.to_str());
        out.push(']');
    }
}

type Map<T> = Vec<(Atom, T)>;

impl<T: ToJson> ToJson for Map<T> {
    fn to_json(&self, out: &mut String, mut indent: Indent) {
        if self.is_empty() {
            out.push_str("{}");
            return;
        }

        out.reserve(indent.len() + 2);
        out.push('{');

        indent.0 += 2;

        for (i, (k, v)) in self.iter().enumerate() {
            out.push_str(indent.to_str());
            out.push('"');
            out.push_str(k);
            out.push_str("\": ");

            v.to_json(out, indent);

            if i != self.len() - 1 {
                out.push(',');
            }
        }

        indent.0 -= 2;

        out.push_str(indent.to_str());
        out.push('}');
    }
}

macro_rules! json {
    () => {};

    (
        const $name:ident: &str = $value:expr;

        $($rest:tt)*
    ) => {
        #[derive(Clone, Copy)]
        #[allow(clippy::upper_case_acronyms)]
        struct $name;

        impl ToJson for $name {
            fn to_json(&self, out: &mut String, _: Indent) {
                const VALUE: &str = $value;

                out.reserve(VALUE.len() + 2);
                out.push('"');
                out.push_str(VALUE);
                out.push('"');
            }
        }

        json! { $($rest)* }
    };

    (
        struct $name:ident {
            $( $field_name:ident: $field_ty:ty $( = $field_str:literal )? , )*
        }

        $($rest:tt)*
    ) => {
        #[derive(Clone)]
        struct $name {
            $( $field_name: $field_ty , )*
        }

        impl ToJson for $name {
            #[allow(unused)]
            fn to_json(&self, out: &mut String, mut indent: Indent) {
                out.reserve(indent.len() + 2);

                indent.0 += 2;

                let mut sep_ch = '{';

                $(
                    if !self.$field_name.skip() {
                        let field_name = [stringify!($field_name), $($field_str)?].last().unwrap();

                        out.reserve(indent.len() + field_name.len() + 6);
                        out.push(sep_ch);
                        out.push_str(indent.to_str());
                        out.push_str("\"");
                        out.push_str(field_name);
                        out.push_str("\": ");
                        self.$field_name.to_json(out, indent);

                        sep_ch = ',';
                    }
                )*

                indent.0 -= 2;

                if sep_ch == '{' {
                    out.push_str("{}");
                    return;
                }

                out.push_str(indent.to_str());
                out.push('}');
            }
        }

        json! { $($rest)* }
    };

    (
        enum $name:ident {
            $( $variant_name:ident { $( $field_name:ident: $field_ty:ty , )* }, )*
        }

        $($rest:tt)*
    ) => {
        #[derive(Clone)]
        #[allow(unused)]
        enum $name {
            $( $variant_name { $( $field_name: $field_ty , )* }, )*
        }

        impl ToJson for $name {
            fn to_json(&self, out: &mut String, mut indent: Indent) {
                out.reserve(indent.len() + 12);
                out.push_str("{");

                indent.0 += 2;

                out.push_str(indent.to_str());
                out.push_str("\"type\": \"");

                match self {
                    $(
                        Self::$variant_name { $( $field_name ),* } => {
                            let len_before = out.len();
                            out.push_str(stringify!($variant_name));
                            out[len_before..].make_ascii_uppercase();
                            out.push_str("\"");

                            $(
                                if !$field_name.skip() {
                                    out.reserve(indent.to_str().len() + stringify!($field_name).len() + 6);
                                    out.push(',');
                                    out.push_str(indent.to_str());
                                    out.push_str("\"");
                                    out.push_str(stringify!($field_name));
                                    out.push_str("\": ");
                                    $field_name.to_json(out, indent);
                                }
                            )*
                        }
                    )*
                }

                indent.0 -= 2;

                out.push_str(indent.to_str());
                out.push('}');
            }
        }

        json! { $($rest)* }
    };
}

json! {
    const SCHEMA: &str = "https://tree-sitter.github.io/tree-sitter/assets/schemas/grammar.schema.json";

    struct Root {
        schema: SCHEMA = "$schema",
        name: Atom,
        word: Option<Atom>,
        rules: Map<Rule>,
        extras: Option<Vec<Rule>>,
        externals: Option<Vec<Rule>>,
        supertypes: Option<Vec<Atom>>,
    }

    enum Rule {
        Blank {},
        String {
            value: Atom,
        },
        Pattern {
            value: Atom,
            flags: Option<Atom>,
        },
        Symbol {
            name: Atom,
        },
        Seq {
            members: Vec<Rule>,
        },
        Choice {
            members: Vec<Rule>,
        },
        Alias {
            value: Atom,
            named: bool,
            content: Box<Rule>,
        },
        Repeat {
            content: Box<Rule>,
        },
        Repeat1 {
            content: Box<Rule>,
        },
        Token {
            content: Box<Rule>,
        },
        ImmediateToken {
            content: Box<Rule>,
        },
        Field {
            name: Atom,
            content: Box<Rule>,
        },
        Prec {
            value: u32,
            content: Box<Rule>,
        },
        PrecLeft {
            value: u32,
            content: Box<Rule>,
        },
        PrecRight {
            value: u32,
            content: Box<Rule>,
        },
    }
}
