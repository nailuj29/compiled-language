use std::sync::LazyLock;

use pest::{
    Parser,
    pratt_parser::{Assoc, PrattParser},
};
use pest_derive::Parser;

static PRATT_PARSER: LazyLock<PrattParser<Rule>> = LazyLock::new(|| {
    use Assoc::*;
    use Rule::*;

    PrattParser::new()
});

#[derive(Parser)]
#[grammar = "grammar.pest"]
struct LanguageParser;
