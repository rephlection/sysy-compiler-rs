#[derive(Debug)]
pub struct CompUnit {
  pub comp_unit_items: Vec<CompUnitItem>,
}

#[derive(Debug)]
pub enum CompUnitItem {
  FuncDef(FuncDef),
}

#[derive(Debug)]
pub struct FuncDef {
  pub func_type: FuncType,
  pub func_f_params: Vec<FuncFParam>,
  pub ident: String,
  pub block: Block,
}

#[derive(Debug)]
pub enum FuncType {
  Void,
  Int,
}

#[derive(Debug)]
pub struct FuncFParam {
  pub b_type: BType,
  pub ident: String,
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
pub enum Decl {
  ConstDecl(ConstDecl),
  VarDecl(VarDecl),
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
pub struct VarDecl {
  pub b_type: BType,
  pub var_defs: Vec<VarDef>,
}

#[derive(Debug)]
pub struct VarDef {
  pub ident: String,
  pub init_val: Option<Value>,
}

#[derive(Debug)]
pub enum Stmt {
  AssignStmt {
    l_val: LVal,
    exp: Value,
  },
  ExpStmt {
    exp: Option<Value>,
  },
  BlockStmt {
    block: Block,
  },
  IfStmt {
    cond: Value,
    then_stmt: Box<Stmt>,
    else_stmt: Option<Box<Stmt>>,
  },
  WhileStmt {
    cond: Value,
    body: Box<Stmt>,
  },
  BreakStmt,
  ContinueStmt,
  ReturnStmt {
    exp: Option<Value>,
  },
}

#[derive(Debug)]
pub enum Value {
  ConstExp(i32),
  LVal(LVal),
  BinaryExp {
    operand_left: Box<Value>,
    operand_right: Box<Value>,
    operator: BinaryOperator,
  },
  UnaryExp {
    operand: Box<Value>,
    operator: UnaryOperator,
  },
  FuncCall {
    ident: String,
    func_r_params: Vec<FuncRParam>,
  },
}

#[derive(Debug)]
pub struct FuncRParam {
  pub exp: Value,
}

#[derive(Debug)]
pub struct LVal {
  pub ident: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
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

impl BinaryOperator {
  pub fn to_koopa_op(self) -> Option<koopa::ir::BinaryOp> {
    match self {
      Self::LogiOr | Self::LogiAnd => None,
      Self::Eq => Some(koopa::ir::BinaryOp::Eq),
      Self::Neq => Some(koopa::ir::BinaryOp::NotEq),
      Self::Lt => Some(koopa::ir::BinaryOp::Lt),
      Self::Gt => Some(koopa::ir::BinaryOp::Gt),
      Self::Leq => Some(koopa::ir::BinaryOp::Le),
      Self::Geq => Some(koopa::ir::BinaryOp::Ge),
      Self::Add => Some(koopa::ir::BinaryOp::Add),
      Self::Sub => Some(koopa::ir::BinaryOp::Sub),
      Self::Mul => Some(koopa::ir::BinaryOp::Mul),
      Self::Div => Some(koopa::ir::BinaryOp::Div),
      Self::Mod => Some(koopa::ir::BinaryOp::Mod),
    }
  }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnaryOperator {
  Add,
  Sub,
  LogiNot,
}
