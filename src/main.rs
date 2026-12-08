use std::env::args;
use std::fs;

use koopa::back::KoopaGenerator;
use sysy_compiler_rs::{
  Error, Result, backend_riscv, frontend_irgen, frontend_parse, koopa_to_text,
};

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

  let src = fs::read_to_string(input)?;
  let ast = frontend_parse(&src)?;
  if mode == Mode::Debug {
    println!("{:#?}", ast);
  }

  let koopa_ir = frontend_irgen(&ast)?;

  match mode {
    Mode::Debug => {
      println!("{}", koopa_to_text(&koopa_ir)?);
      print!("{}", backend_riscv(&koopa_ir));
    }
    Mode::Koopa => {
      KoopaGenerator::from_path(&output)?.generate_on(&koopa_ir)?;
    }
    Mode::Riscv => {
      fs::write(output, backend_riscv(&koopa_ir))?;
    }
  }

  Ok(())
}
