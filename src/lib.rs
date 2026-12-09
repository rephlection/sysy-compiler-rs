use koopa::back::KoopaGenerator;
use koopa::ir;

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

  #[error("break outside while loop")]
  BreakOutsideLoop,

  #[error("continue outside while loop")]
  ContinueOutsideLoop,

  #[error("void type is not allowed here: {0}")]
  InvalidVoidType(String),

  #[error("invalid array dimension: {0}")]
  InvalidArrayDim(i32),

  #[error("invalid initializer: {0}")]
  InvalidInitVal(String),
}

pub type Result<T> = std::result::Result<T, Error>;

// ============================================================================
// `frontend_*`: SysY source -> AST -> Koopa IR
// ============================================================================

pub fn frontend_parse(src: &str) -> Result<frontend::ast::CompUnit> {
  let lexer = frontend::lexer::Lexer::new(src);
  frontend::parser::CompUnitParser::new()
    .parse(lexer)
    .map_err(|err| Error::Parse(err.to_string()))
}

pub fn frontend_irgen(ast: &frontend::ast::CompUnit) -> Result<ir::Program> {
  ir::Type::set_ptr_size(4);
  frontend::irgen::generate_koopa(ast)
}

pub fn frontend_koopa(src: &str) -> Result<ir::Program> {
  let ast = frontend_parse(src)?;
  frontend_irgen(&ast)
}

pub fn frontend_koopa_text(src: &str) -> Result<String> {
  let program = frontend_koopa(src)?;
  koopa_to_text(&program)
}

// ============================================================================
// Koopa IR serialization
// ============================================================================

pub fn koopa_to_text(program: &ir::Program) -> Result<String> {
  let mut generator = KoopaGenerator::new(Vec::new());
  generator.generate_on(program)?;
  Ok(String::from_utf8(generator.writer()).expect("KoopaGenerator output must be valid UTF-8"))
}

// ============================================================================
// `backend_*` & end-to-end compilation
// ============================================================================

pub fn backend_riscv(program: &ir::Program) -> String {
  ir::Type::set_ptr_size(4);
  backend::codegen::generate_riscv(program)
}

pub fn compile_riscv(src: &str) -> Result<String> {
  let program = frontend_koopa(src)?;
  Ok(backend_riscv(&program))
}
