use logos::Logos;
use std::fmt;
use std::num::ParseIntError;

#[derive(Default, Debug, Clone, PartialEq, thiserror::Error)]
pub enum LexicalError {
  #[error("Invalid integer: {0}")]
  InvalidInteger(#[from] ParseIntError),

  #[default]
  #[error("Invalid token: ")]
  InvalidToken,
}

#[derive(Logos, Clone, Debug, PartialEq)]
#[logos(
    skip r"\s+",
    skip r"//[^\n\r]*[\n\r]*",
    skip r"/\*[^*]*\*+(?:[^/*][^*]*\*+)*/",
    error = LexicalError
)]
pub enum Token {
  #[token("int")]
  KeywordInt,
  #[token("void")]
  KeywordVoid,
  #[token("return")]
  KeywordReturn,
  #[token("const")]
  KeywordConst,
  #[token("if")]
  KeywordIf,
  #[token("else")]
  KeywordElse,
  #[token("while")]
  KeywordWhile,
  #[token("break")]
  KeywordBreak,
  #[token("continue")]
  KeywordContinue,

  #[regex("[_a-zA-Z][_0-9a-zA-Z]*", |lex| lex.slice().to_string())]
  Identifier(String),

  #[regex("[1-9][0-9]*", |lex| lex.slice().parse::<i32>())]
  Decimal(i32),
  #[regex("0[0-7]*", |lex| i32::from_str_radix(lex.slice(), 8))]
  Octal(i32),
  #[regex("0[xX][0-9a-fA-F]+", |lex| i32::from_str_radix(&lex.slice()[2..], 16))]
  Hex(i32),

  #[token("{")]
  LCurly,
  #[token("}")]
  RCurly,
  #[token("[")]
  LBrack,
  #[token("]")]
  RBrack,
  #[token("(")]
  LParen,
  #[token(")")]
  RParen,
  #[token("=")]
  Assign,
  #[token(";")]
  Semicolon,
  #[token(",")]
  Comma,

  #[token("+")]
  OperatorAdd,
  #[token("-")]
  OperatorSub,
  #[token("*")]
  OperatorMul,
  #[token("/")]
  OperatorDiv,
  #[token("!")]
  OperatorLogiNot,
  #[token("%")]
  OperatorMod,
  #[token("||")]
  OperatorLogiOr,
  #[token("&&")]
  OperatorLogiAnd,
  #[token("==")]
  OperatorEq,
  #[token("!=")]
  OperatorNeq,
  #[token("<")]
  OperatorLt,
  #[token(">")]
  OperatorGt,
  #[token("<=")]
  OperatorLeq,
  #[token(">=")]
  OperatorGeq,
}

impl fmt::Display for Token {
  fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
    write!(f, "{:?}", self)
  }
}
