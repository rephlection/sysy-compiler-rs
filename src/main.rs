use koopa::back::KoopaGenerator;
use std::env::args;
use std::fs;
use thiserror;

pub mod frontend;

#[derive(thiserror::Error, Debug)]
pub enum Error {
  #[error("IO error: {0}")]
  Io(#[from] std::io::Error),

  #[error("Other error: {0}")]
  Other(String),
}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(PartialEq)]
enum Mode {
  Koopa,
  Debug,
}

fn main() -> Result<()> {
  // $0 <mode> <input> -o <output>
  let mut args = args();
  args.next();
  let mode = args.next().unwrap();
  let mode = match mode.as_str() {
    "-koopa" => Mode::Koopa,
    "-debug" => Mode::Debug,
    _ => return Err(Error::Other(format!("Invalid mode"))),
  };
  let input = args.next().unwrap();
  args.next();
  let output = args.next().unwrap();

  let input = fs::read_to_string(input)?;

  let lexer = frontend::lexer::Lexer::new(&input);
  let ast = frontend::parser::CompUnitParser::new()
    .parse(lexer)
    .unwrap();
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
  } else if mode == Mode::Koopa {
    KoopaGenerator::from_path(&output)?.generate_on(&koopa_ir)?;
  }

  Ok(())
}
