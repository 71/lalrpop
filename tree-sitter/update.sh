#!/usr/bin/env -S bash -euo pipefail

cd "$(git rev-parse --show-toplevel)/tree-sitter"

grammar=../lalrpop/src/parser/lrgrammar.lalrpop

# Generate grammar.json.
cargo run -- --ts-name lalrpop --out-dir src "$grammar"
rm src/*.rs

# Update generated tree-sitter sources.
pnpx tree-sitter-cli generate src/grammar.json

# Parse the grammar file with tree-sitter.
pnpx tree-sitter-cli parse --grammar-path . "$grammar"
