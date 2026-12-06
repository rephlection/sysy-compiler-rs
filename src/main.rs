use koopa::back::KoopaGenerator;
use std::env::args;
use std::fs;
use std::io::Write;

pub mod backend;
pub mod frontend;

#[derive(thiserror::Error, Debug)]
pub enum Error {
  #[error("IO error: {0}")]
  Io(#[from] std::io::Error),

  #[error("CLI error: {0}")]
  Cli(String),

  #[error("parse error: {0}")]
  Parse(String),

  #[error("undefined symbol: {0}")]
  UndefinedSymbol(String),

  #[error("duplicate symbol in same scope: {0}")]
  DuplicateSymbol(String),

  #[error("cannot assign to constant: {0}")]
  AssignToConst(String),

  #[error("expression is not a compile-time constant")]
  NonConstExpr,

  #[error("division or modulo by zero in constant expression")]
  DivByZero,

  #[error("other error: {0}")]
  Other(String),
}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(PartialEq)]
enum Mode {
  Koopa,
  Riscv,
  Debug,
}

fn main() -> Result<()> {
  koopa::ir::Type::set_ptr_size(4);

  // $0 <mode> <input> -o <output>
  let mut args = args();
  args.next();
  let mode = args
    .next()
    .ok_or_else(|| Error::Cli("missing mode".into()))?;
  let mode = match mode.as_str() {
    "-koopa" => Mode::Koopa,
    "-riscv" => Mode::Riscv,
    "-debug" => Mode::Debug,
    other => return Err(Error::Cli(format!("invalid mode: {other}"))),
  };
  let input = args
    .next()
    .ok_or_else(|| Error::Cli("missing input path".into()))?;
  args
    .next()
    .ok_or_else(|| Error::Cli("missing -o flag".into()))?;
  let output = args
    .next()
    .ok_or_else(|| Error::Cli("missing output path".into()))?;

  let input = fs::read_to_string(input)?;

  let lexer = frontend::lexer::Lexer::new(&input);
  let ast = frontend::parser::CompUnitParser::new()
    .parse(lexer)
    .map_err(|err| Error::Parse(err.to_string()))?;
  if mode == Mode::Debug {
    println!("{:#?}", ast);
  }

  let koopa_ir = frontend::irgen::generate_koopa(&ast)?;

  if mode == Mode::Debug {
    let mut text_form_generator = KoopaGenerator::new(Vec::new());
    text_form_generator.generate_on(&koopa_ir)?;
    let text_form_ir = String::from_utf8(text_form_generator.writer())
      .expect("KoopaGenerator output must be valid UTF-8");
    println!("{text_form_ir}");

    let code = backend::codegen::generate_riscv(&koopa_ir)?;
    for line in code {
      println!("{line}");
    }
  } else if mode == Mode::Koopa {
    KoopaGenerator::from_path(&output)?.generate_on(&koopa_ir)?;
  } else if mode == Mode::Riscv {
    let code = backend::codegen::generate_riscv(&koopa_ir)?;
    let mut output = fs::File::create(output)?;
    for line in code {
      writeln!(output, "{line}")?;
    }
  }

  Ok(())
}
