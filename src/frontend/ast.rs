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
}

#[derive(Debug)]
pub struct LVal {
  pub ident: String,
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
pub enum BinaryOpError {
  LogiOr,
  LogiAnd,
}

impl TryFrom<&BinaryOperator> for koopa::ir::BinaryOp {
  type Error = BinaryOpError;
  fn try_from(op: &BinaryOperator) -> Result<Self, Self::Error> {
    match op {
      BinaryOperator::LogiOr => Err(BinaryOpError::LogiOr),
      BinaryOperator::LogiAnd => Err(BinaryOpError::LogiAnd),
      BinaryOperator::Eq => Ok(Self::Eq),
      BinaryOperator::Neq => Ok(Self::NotEq),
      BinaryOperator::Lt => Ok(Self::Lt),
      BinaryOperator::Gt => Ok(Self::Gt),
      BinaryOperator::Leq => Ok(Self::Le),
      BinaryOperator::Geq => Ok(Self::Ge),
      BinaryOperator::Add => Ok(Self::Add),
      BinaryOperator::Sub => Ok(Self::Sub),
      BinaryOperator::Mul => Ok(Self::Mul),
      BinaryOperator::Div => Ok(Self::Div),
      BinaryOperator::Mod => Ok(Self::Mod),
    }
  }
}

#[derive(Debug, PartialEq)]
pub enum UnaryOperator {
  Add,
  Sub,
  LogiNot,
}
