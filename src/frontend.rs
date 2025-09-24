use lalrpop_util::lalrpop_mod;
pub mod tokens;
pub mod lexer;
pub mod ast;
pub mod irgen;

lalrpop_mod!(
  #[allow(clippy::ptr_arg)]
  #[rustfmt::skip]
  pub parser, "/frontend/parser.rs"
);
