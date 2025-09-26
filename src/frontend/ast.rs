#[derive(Debug)]
pub struct CompUnit {
  pub func_def: FuncDef,
}

#[derive(Debug)]
pub struct FuncDef {
  pub func_type: FuncType,
  pub ident: String,
  pub block: Block,
}

#[derive(Debug)]
pub enum FuncType {
  Int,
}

#[derive(Debug)]
pub struct Block {
  pub block_items: Vec<BlockItem>,
}

#[derive(Debug)]
pub enum BlockItem {
  Decl(Decl),
  Stmt(Stmt),
}

#[derive(Debug)]
pub struct Decl {
  pub const_decl: ConstDecl,
}

#[derive(Debug)]
pub struct ConstDecl {
  pub b_type: BType,
  pub const_defs: Vec<ConstDef>,
}

#[derive(Debug)]
pub enum BType {
  Int,
}

#[derive(Debug)]
pub struct ConstDef {
  pub ident: String,
  pub const_init_val: Value,
}

#[derive(Debug)]
pub struct Stmt {
  pub exp: Value,
}

#[derive(Debug)]
pub enum Value {
  ConstExp(i32),
  LVal {
    ident: String,
  },
  BinaryExp {
    operand_left: Box<Value>,
    operand_right: Box<Value>,
    operator: BinaryOperator,
  },
  UnaryExp {
    operand: Box<Value>,
    operator: UnaryOperator,
  },
}

#[derive(Debug, PartialEq)]
pub enum BinaryOperator {
  LogiOr,
  LogiAnd,
  Eq,
  Neq,
  Lt,
  Gt,
  Leq,
  Geq,
  Add,
  Sub,
  Mul,
  Div,
  Mod,
}

#[derive(Debug, PartialEq)]
pub enum UnaryOperator {
  Add,
  Sub,
  LogiNot,
}
