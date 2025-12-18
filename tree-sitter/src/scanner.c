#include "tree_sitter/parser.h"

// Must be kept in sync with lalrpop/src/tok/mod.rs.
enum TokenType {
    Enum,
    Extern,
    Grammar,
    Match,
    Else,
    If,
    Mut,
    Pub,
    In,
    Type,
    Where,
    For,
    Bang,
    Use,
    Dyn,

    Escape,
    Id,
    MacroId,
    Lifetime,
    StringLiteral,
    CharLiteral,
    RegexLiteral,

    Ampersand,
    BangEquals,
    BangTilde,
    Colon,
    ColonColon,
    Comma,
    DotDot,
    Equals,
    EqualsEquals,
    EqualsGreaterThanCode,
    EqualsGreaterThanQuestionCode,
    EqualsGreaterThanLookahead,
    EqualsGreaterThanLookbehind,
    GreaterThan,
    Hash,
    ShebangAttribute,
    LeftBrace,
    LeftBracket,
    LeftParen,
    LessThan,
    Lookahead,
    Lookbehind,
    MinusGreaterThan,
    Plus,
    Question,
    RightBrace,
    RightBracket,
    RightParen,
    Semi,
    Star,
    TildeTilde,
    Underscore,

    StartGrammar,
    StartPattern,
    StartMatchMapping,
    StartTypeRef,
    StartGrammarWhereClauses,
};

// -------------------------------------------------------------------------------------------------
// MARK: Lifecycle

void* tree_sitter_lalrpop_external_scanner_create() {
    return NULL;
}
void tree_sitter_lalrpop_external_scanner_destroy(void* payload) {
    (void)payload;
}

unsigned tree_sitter_lalrpop_external_scanner_serialize(void* payload, char* buffer) {
    (void)payload;
    (void)buffer;
    return 0;
}
void tree_sitter_lalrpop_external_scanner_deserialize(void* payload, const char* buffer, unsigned length) {
    (void)payload;
    (void)buffer;
    (void)length;
}

// -------------------------------------------------------------------------------------------------
// MARK: Scan macros

#define ADVANCE_AND_RETURN(TOKEN) \
    lexer->advance(lexer, /* skip= */ false); \
    lexer->result_symbol = TOKEN; \
    return true

#define ONE_LETTER_TOKEN(CHAR, TOKEN) \
    case CHAR: \
        ADVANCE_AND_RETURN(TOKEN)

#define TWO_LETTER_TOKEN(C0, C1, TOKEN) \
    case C0: \
        lexer->advance(lexer, /* skip= */ false); \
        if (lexer->lookahead != C1) return false; \
        ADVANCE_AND_RETURN(TOKEN)

#define TWO_LETTER_TOKEN_ALT(C0, C1, T1, C2, T2) \
    case C0: \
        lexer->advance(lexer, /* skip= */ false); \
        if (lexer->lookahead == C1) { \
            lexer->advance(lexer, /* skip= */ false); \
            lexer->result_symbol = T1; \
        } else if (lexer->lookahead == C2) { \
            lexer->advance(lexer, /* skip= */ false); \
            lexer->result_symbol = T2; \
        } else return false; \
        return true

#define TAKE_WHILE(ID, COND, SKIP) \
    for (uint32_t ID = lexer->lookahead; (COND); ID = lexer->lookahead) { \
        lexer->advance(lexer, /* skip= */ SKIP); \
    }

#define TAKE_UNTIL(ID, COND, SKIP) \
    TAKE_WHILE(ID, !(COND), SKIP)

// -------------------------------------------------------------------------------------------------
// MARK: Scan primitives

// Unlike LALRPOP, we don't have access to Unicode so we only support ASCII.

static bool is_identifier_start(uint32_t c) {
    return c == '_' || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z');
}

static bool is_identifier_continue(uint32_t c) {
    return is_identifier_start(c) || (c >= '0' && c <= '9');
}

// -------------------------------------------------------------------------------------------------
// MARK: Scan helpers

static bool code(TSLexer* lexer) {

}

static bool right_arrow(TSLexer* lexer) {

}

static bool shebang_attribute(TSLexer* lexer) {

}

static bool escape(TSLexer* lexer) {

}

static bool lifetimeish(TSLexer* lexer) {

}

static bool string_literal(TSLexer* lexer) {

}

static bool block_comment(TSLexer* lexer) {

}

static bool regex_literal(TSLexer* lexer) {

}

typedef struct keyword_tree {
    enum TokenType tt;
    const struct keyword_tree* next[26];
} keyword_tree_t;

static bool identifierish(TSLexer* lexer) {

#define TREE_TT(TT) .tt = TT

#define TREE_KW1(A, ...) .next[A - 'a'] = & (struct keyword_tree) { .tt = Id, __VA_ARGS__ }
#define TREE_KW2(A, B, ...) TREE_KW1(A, TREE_KW1(B, __VA_ARGS__))
#define TREE_KW3(A, B, C, ...) TREE_KW2(A, B, TREE_KW1(C, __VA_ARGS__))
#define TREE_KW4(A, B, C, D, ...) TREE_KW2(A, B, TREE_KW2(C, D, __VA_ARGS__))
#define TREE_KW5(A, B, C, D, E, ...) TREE_KW4(A, B, C, D, TREE_KW1(E, __VA_ARGS__))
#define TREE_KW7(A, B, C, D, E, F, G, ...) TREE_KW4(A, B, C, D, TREE_KW3(E, F, G, __VA_ARGS__))

    // This is not static since C doesn't support pointers in constant expressions. Hopefully the
    // compiler will optimize it properly.
    const keyword_tree_t KW_TREE = {
        // ("dyn", Dyn),
        // ("else", Else),
        // ("enum", Enum),
        // ("extern", Extern),
        // ("for", For),
        // ("grammar", Grammar),
        // ("if", If),
        // ("in", In),
        // ("match", Match),
        // ("mut", Mut),
        // ("pub", Pub),
        // ("type", Type),
        // ("where", Where),
        TREE_KW3('d', 'y', 'n', TREE_TT(Dyn)),
        TREE_KW1('e',
            TREE_KW3('l', 's', 'e', TREE_TT(Else)),
            TREE_KW3('n', 'u', 'm', TREE_TT(Enum)),
            TREE_KW5('x', 't', 'e', 'r', 'n', TREE_TT(Extern)),
        ),
        TREE_KW3('f', 'o', 'r', TREE_TT(For)),
        TREE_KW7('g', 'r', 'a', 'm', 'm', 'a', 'r', TREE_TT(Grammar)),
        TREE_KW1('i',
            TREE_KW1('f', TREE_TT(If)),
            TREE_KW1('n', TREE_TT(In)),
        ),
        TREE_KW1('m',
            TREE_KW4('a', 't', 'c', 'h', TREE_TT(Match)),
            TREE_KW2('u', 't', TREE_TT(Mut)),
        ),
        TREE_KW3('p', 'u', 'b', TREE_TT(Pub)),
        TREE_KW4('t', 'y', 'p', 'e', TREE_TT(Type)),
        TREE_KW3('u', 's', 'e', TREE_TT(Use)),
        TREE_KW5('w', 'h', 'e', 'r', 'e', TREE_TT(Where)),
    };

    const keyword_tree_t* node = &KW_TREE;

    while (is_identifier_continue(lexer->lookahead)) {
        if (node != NULL) {
            if ('a' <= lexer->lookahead && lexer->lookahead <= 'z') {
                node = node->next[lexer->lookahead - 'a'];
            } else {
                node = NULL;
            }
        }

        lexer->advance(lexer, /* skip= */ false);
    }

    if (node != NULL && node->tt != Id) {
        if (node->tt != Use) {
            lexer->result_symbol = node->tt;
            return true;
        }
        lexer->result_symbol = Use;
        return code(lexer);
    }

    if (lexer->lookahead == '<') {
        lexer->result_symbol = MacroId;
    } else {
        lexer->result_symbol = Id;
    }
    return true;
}

// -------------------------------------------------------------------------------------------------
// MARK: Scan

bool tree_sitter_lalrpop_external_scanner_scan(
  void* payload,
  TSLexer* lexer,
  const bool* valid_symbols
) {
    (void)payload;
    (void)valid_symbols;

    sw: switch (lexer->lookahead) {

    ONE_LETTER_TOKEN('&', Ampersand);

    case '!':
        lexer->advance(lexer, /* skip= */ false);

        if (lexer->lookahead == '=') {
            ADVANCE_AND_RETURN(BangEquals);
        }
        if (lexer->lookahead == '~') {
            ADVANCE_AND_RETURN(BangTilde);
        }
        lexer->result_symbol = Bang;
        return true;

    case ':':
        lexer->advance(lexer, /* skip= */ false);

        if (lexer->lookahead == ':') {
            ADVANCE_AND_RETURN(ColonColon);
        }
        lexer->result_symbol = Colon;
        return true;

    ONE_LETTER_TOKEN(',', Comma);

    TWO_LETTER_TOKEN('.', '.', DotDot);

    case '=':
        lexer->advance(lexer, /* skip= */ false);

        if (lexer->lookahead == '=') {
            ADVANCE_AND_RETURN(EqualsEquals);
        }
        if (lexer->lookahead == '>') {
            lexer->advance(lexer, /* skip= */ false);

            return right_arrow(lexer);
        }
        ADVANCE_AND_RETURN(Equals);

    case '#':
        lexer->advance(lexer, /* skip= */ false);

        lexer->mark_end(lexer);
        if (!shebang_attribute(lexer)) {
            ADVANCE_AND_RETURN(Hash);
        }
        lexer->mark_end(lexer);
        return true;

    ONE_LETTER_TOKEN('>', GreaterThan);
    ONE_LETTER_TOKEN('{', LeftBrace);
    ONE_LETTER_TOKEN('[', LeftBracket);
    ONE_LETTER_TOKEN('(', LeftParen);
    ONE_LETTER_TOKEN('<', LessThan);

    case '@':
        lexer->advance(lexer, /* skip= */ false);

        if (lexer->lookahead == 'L') {
            ADVANCE_AND_RETURN(Lookahead);
        }
        if (lexer->lookahead == 'R') {
            ADVANCE_AND_RETURN(Lookbehind);
        }
        break;

    ONE_LETTER_TOKEN('+', Plus);
    ONE_LETTER_TOKEN('?', Question);
    ONE_LETTER_TOKEN('}', RightBrace);
    ONE_LETTER_TOKEN(']', RightBracket);
    ONE_LETTER_TOKEN(')', RightParen);
    ONE_LETTER_TOKEN(';', Semi);
    ONE_LETTER_TOKEN('*', Star);

    TWO_LETTER_TOKEN('~', '~', TildeTilde);

    case '`':
        lexer->advance(lexer, /* skip= */ false);

        return escape(lexer);

    case '\'':
        lexer->advance(lexer, /* skip= */ false);

        return lifetimeish(lexer);

    case '"':
        lexer->advance(lexer, /* skip= */ false);

        return string_literal(lexer);

    case '/':
        lexer->advance(lexer, /* skip= */ true);

        if (lexer->lookahead == '/') {
            lexer->advance(lexer, /* skip= */ true);

            TAKE_UNTIL(c, c == '\n', /* SKIP= */ true);

            goto sw;
        }
        if (lexer->lookahead == '*') {
            lexer->advance(lexer, /* skip= */ true);

            if (!block_comment(lexer)) {
                // LALRPOP displays an error here, but since our goal here is to generate a tree,
                // we simply return true.
                return true;
            }

            goto sw;
        }
        break;

    TWO_LETTER_TOKEN('-', '>', MinusGreaterThan);

    case ' ':
    case '\t':
    case '\r':
    case '\n':
        lexer->advance(lexer, /* skip= */ true);

        goto sw;

    case 'r':
        lexer->advance(lexer, /* skip= */ false);

        if (lexer->lookahead == '#' || lexer->lookahead == '"') {
            return regex_literal(lexer);
        }
        return identifierish(lexer);

    case '_':
        lexer->advance(lexer, /* skip= */ false);

        if (!is_identifier_continue(lexer->lookahead)) {
            lexer->result_symbol = Underscore;
            return true;
        }
        return identifierish(lexer);

    default:
        if (is_identifier_start(lexer->lookahead)) {
            lexer->advance(lexer, /* skip= */ false);

            return identifierish(lexer);
        }
        break;
    }

    return false;
}
