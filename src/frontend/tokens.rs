use logos::Logos;
use std::fmt;
use std::num::ParseIntError;

#[derive(Default, Debug, Clone, PartialEq)]
pub enum LexicalError {
  InvalidInteger(ParseIntError),
  #[default]
  InvalidToken,
}

impl From<ParseIntError> for LexicalError {
  fn from(err: ParseIntError) -> Self {
    LexicalError::InvalidInteger(err)
  }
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
  #[token("return")]
  KeywordReturn,
  #[token("const")]
  KeywordConst,

  #[regex("[_a-zA-Z][_0-9a-zA-Z]*", |lex| lex.slice().to_string())]
  Identifier(String),

  //   #[regex("[1-9][0-9]*", |lex| lex.slice().parse())]
  //   Integer(i32),
  #[regex("[1-9][0-9]*", |lex| i32::from_str_radix(lex.slice(), 10).unwrap())]
  Decimal(i32),
  #[regex("0[0-7]*", |lex| i32::from_str_radix(lex.slice(), 8).unwrap())]
  Octal(i32),
  #[regex("0[xX][0-9a-fA-F]+", |lex| i32::from_str_radix(&lex.slice()[2..], 16).unwrap())]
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
