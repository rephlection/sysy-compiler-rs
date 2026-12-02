use koopa::back::KoopaGenerator;
use std::env::args;
use std::fs;
use std::io::Write;
use thiserror;

pub mod backend;
pub mod frontend;

#[derive(thiserror::Error, Debug)]
pub enum Error {
  #[error("IO error: {0}")]
  Io(#[from] std::io::Error),

  #[error("Other error: {0}")]
  Other(String),
}
pub type Result<T> = std::result::Result<T, Error>;
// pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(PartialEq)]
enum Mode {
  Koopa,
  Riscv,
  Debug,
}

fn main() -> Result<()> {
  // $0 <mode> <input> -o <output>
  let mut args = args();
  args.next();
  let mode = args.next().unwrap();
  let mode = match mode.as_str() {
    "-koopa" => Mode::Koopa,
    "-riscv" => Mode::Riscv,
    "-debug" => Mode::Debug,
    _ => return Err(Error::Other("Invalid mode".to_string())),
  };
  let input = args.next().unwrap();
  args.next();
  let output = args.next().unwrap();

  let input = fs::read_to_string(input)?;

  let lexer = frontend::lexer::Lexer::new(&input);
  let ast = frontend::parser::CompUnitParser::new()
    .parse(lexer)
    .map_err(|err| Error::Other(format!("parse error: {err}")))?;
  if mode == Mode::Debug {
    println!("{:#?}", ast);
  }

  let koopa_ir = frontend::irgen::generate_koopa(&ast).unwrap();

  if mode == Mode::Debug {
    let mut text_form_generator = KoopaGenerator::new(Vec::new());
    text_form_generator.generate_on(&koopa_ir).unwrap();
    let text_form_ir = std::str::from_utf8(&text_form_generator.writer())
      .unwrap()
      .to_string();
    println!("{}", text_form_ir);
    // fs::write(output, text_form_ir)?;

    let code = backend::codegen::generate_riscv(&koopa_ir)?;
    for line in code {
      println!("{}", line);
    }
  } else if mode == Mode::Koopa {
    KoopaGenerator::from_path(&output)?.generate_on(&koopa_ir)?;
  } else if mode == Mode::Riscv {
    let code = backend::codegen::generate_riscv(&koopa_ir)?;
    let mut output = fs::File::create(output)?;
    for line in code {
      writeln!(output, "{}", line)?;
    }
  }

  Ok(())
}
