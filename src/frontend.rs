use lalrpop_util::lalrpop_mod;
pub mod ast;
pub mod irgen;
pub mod lexer;
pub mod tokens;

lalrpop_mod!(
  #[allow(clippy::ptr_arg)]
  #[rustfmt::skip]
  pub parser, "/frontend/parser.rs"
);
