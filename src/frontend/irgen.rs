use super::ast;
use crate::{Error, Result, frontend::ast::BinaryOpError};
use koopa::ir::{
  self,
  builder::{BasicBlockBuilder, LocalInstBuilder, ValueBuilder},
  types::Type,
};

pub mod context;

pub fn generate_koopa(ast: &ast::CompUnit) -> Result<ir::Program> {
  let mut ctx = context::Context::new();
  ast.generate(&mut ctx)?;
  Ok(ctx.program)
}

pub enum ValueWrapper {
  Const(i32),
  IrValue(ir::Value),
}

trait KoopaGenerator {
  type T;

  fn generate(&self, ctx: &mut context::Context) -> Result<Self::T>;
}

impl KoopaGenerator for ast::CompUnit {
  type T = ();

  fn generate(&self, ctx: &mut context::Context) -> Result<Self::T> {
    ctx.enter_block();
    self.func_def.generate(ctx)?;
    ctx.exit_block();
    Ok(())
  }
}

impl KoopaGenerator for ast::FuncDef {
  type T = ();

  fn generate(&self, ctx: &mut context::Context) -> Result<Self::T> {
    let program = &mut ctx.program;

    // create function in program
    let func_type = match self.func_type {
      ast::FuncType::Int => ir::Type::get_i32(),
    };
    let function_data = ir::FunctionData::new(format!("@{}", self.ident), Vec::new(), func_type);
    let func = program.new_func(function_data);

    ctx.function = Some(func);

    // create entry bb in program
    let entry = ctx
      .dfg_mut()
      .unwrap()
      .new_bb()
      .basic_block(Some("%entry".into())); // also format! or to_string
    ctx
      .layout_mut()
      .unwrap()
      .bbs_mut()
      .push_key_back(entry)
      .unwrap();

    ctx.basic_block = Some(entry);

    for block_item in &self.block.block_items {
      if ctx.basic_block.is_none() {
        // return early
        break;
      }
      match block_item {
        ast::BlockItem::Decl(decl) => {
          decl.generate(ctx)?;
        }
        ast::BlockItem::Stmt(stmt) => {
          stmt.generate(ctx)?;
        }
      }
    }

    Ok(())
  }
}

impl KoopaGenerator for ast::Decl {
  type T = ();

  fn generate(&self, ctx: &mut context::Context) -> Result<Self::T> {
    match self {
      ast::Decl::ConstDecl(const_decl) => match const_decl.b_type {
        ast::BType::Int => {
          for const_def in &const_decl.const_defs {
            let value = &const_def.const_init_val.generate(ctx)?;
            if let ValueWrapper::Const(val) = value {
              ctx.add_symbol(&const_def.ident, context::Symbol::Const(*val))?;
            } else {
              dbg!("Unresolved Const Init Val");
            }
          }
        }
      },
      ast::Decl::VarDecl(var_decl) => match var_decl.b_type {
        ast::BType::Int => {
          for var_def in &var_decl.var_defs {
            let init_val = match &var_def.init_val {
              Some(init_val) => match init_val.generate(ctx)? {
                ValueWrapper::Const(val) => ctx.dfg_mut().unwrap().new_value().integer(val),
                ValueWrapper::IrValue(value) => value,
              },
              None => ctx.dfg_mut().unwrap().new_value().integer(0),
            };

            let bb = ctx.basic_block.unwrap();

            let alloc = ctx.dfg_mut().unwrap().new_value().alloc(Type::get_i32());
            ctx
              .layout_mut()
              .unwrap()
              .bb_mut(bb)
              .insts_mut()
              .push_key_back(alloc)
              .unwrap();

            let store = ctx.dfg_mut().unwrap().new_value().store(init_val, alloc);
            ctx
              .layout_mut()
              .unwrap()
              .bb_mut(bb)
              .insts_mut()
              .push_key_back(store)
              .unwrap();

            ctx.add_symbol(&var_def.ident, context::Symbol::Var(alloc))?;
          }
        }
      },
    };
    Ok(())
  }
}

impl KoopaGenerator for ast::Stmt {
  type T = ();

  fn generate(&self, ctx: &mut context::Context) -> Result<Self::T> {
    match self {
      ast::Stmt::AssignStmt { l_val, exp } => {
        let dest = ctx
          .get_symbol(&l_val.ident)
          .ok_or(Error::Other("Unidentified symbol name".to_string()))?
          .clone();
        let dest = match dest {
          context::Symbol::Var(value) => value,
          context::Symbol::Const(_) => {
            return Err(Error::Other("Cannot assign to const".to_string()));
          }
        };

        let exp = match exp.generate(ctx)? {
          ValueWrapper::Const(val) => ctx.dfg_mut().unwrap().new_value().integer(val),
          ValueWrapper::IrValue(value) => value,
        };

        let bb = ctx.basic_block.unwrap();

        let store = ctx.dfg_mut().unwrap().new_value().store(exp, dest);
        ctx
          .layout_mut()
          .unwrap()
          .bb_mut(bb)
          .insts_mut()
          .push_key_back(store)
          .unwrap();
      }
      ast::Stmt::ExpStmt { exp } => {
        if let Some(exp) = exp {
          exp.generate(ctx)?;
        }
      }
      ast::Stmt::ReturnStmt { exp } => {
        let ret_val = match exp {
          Some(exp) => {
            let exp = match exp.generate(ctx)? {
              ValueWrapper::Const(val) => ctx.dfg_mut().unwrap().new_value().integer(val),
              ValueWrapper::IrValue(value) => value,
            };
            Some(exp)
          }
          None => None,
        };

        let bb = ctx.basic_block.unwrap();

        let ret = ctx.dfg_mut().unwrap().new_value().ret(ret_val);
        ctx
          .layout_mut()
          .unwrap()
          .bb_mut(bb)
          .insts_mut()
          .push_key_back(ret)
          .unwrap();

        // return early
        ctx.basic_block = None;
      }
      ast::Stmt::IfStmt { .. } => todo!("lv6 if-else"),
      ast::Stmt::BlockStmt { block } => {
        ctx.enter_block();
        for block_item in &block.block_items {
          if ctx.basic_block.is_none() {
            // return early
            break;
          }
          match block_item {
            ast::BlockItem::Decl(decl) => {
              decl.generate(ctx)?;
            }
            ast::BlockItem::Stmt(stmt) => {
              stmt.generate(ctx)?;
            }
          }
        }
        ctx.exit_block();
      }
    }
    Ok(())
  }
}

impl KoopaGenerator for ast::Value {
  type T = ValueWrapper;

  fn generate(&self, ctx: &mut context::Context) -> Result<Self::T> {
    let value = match self {
      ast::Value::ConstExp(val) => ValueWrapper::Const(*val),
      ast::Value::LVal(l_val) => {
        match ctx
          .get_symbol(&l_val.ident)
          .ok_or(Error::Other("".to_string()))?
          .clone()
        {
          context::Symbol::Const(val) => ValueWrapper::Const(val),
          context::Symbol::Var(alloc) => {
            let bb = ctx.basic_block.unwrap();
            let load = ctx.dfg_mut().unwrap().new_value().load(alloc);
            ctx
              .layout_mut()
              .unwrap()
              .bb_mut(bb)
              .insts_mut()
              .push_key_back(load)
              .unwrap();
            ValueWrapper::IrValue(load)
          }
        }
      }
      ast::Value::UnaryExp { operand, operator } => match operand.generate(ctx)? {
        ValueWrapper::Const(val) => match operator {
          ast::UnaryOperator::Add => ValueWrapper::Const(val),
          ast::UnaryOperator::Sub => ValueWrapper::Const(-val),
          ast::UnaryOperator::LogiNot => ValueWrapper::Const(if val == 0 { 1 } else { 0 }),
        },
        ValueWrapper::IrValue(value) => match operator {
          ast::UnaryOperator::Add => ValueWrapper::IrValue(value),
          ast::UnaryOperator::Sub => {
            let bb = ctx.basic_block.unwrap();
            let zero = ctx.dfg_mut().unwrap().new_value().integer(0);
            let sub = ctx
              .dfg_mut()
              .unwrap()
              .new_value()
              .binary(ir::BinaryOp::Sub, zero, value);
            ctx
              .layout_mut()
              .unwrap()
              .bb_mut(bb)
              .insts_mut()
              .push_key_back(sub)
              .unwrap();
            ValueWrapper::IrValue(sub)
          }
          ast::UnaryOperator::LogiNot => {
            let bb = ctx.basic_block.unwrap();
            let zero = ctx.dfg_mut().unwrap().new_value().integer(0);
            let eq = ctx
              .dfg_mut()
              .unwrap()
              .new_value()
              .binary(ir::BinaryOp::Eq, value, zero);
            ctx
              .layout_mut()
              .unwrap()
              .bb_mut(bb)
              .insts_mut()
              .push_key_back(eq)
              .unwrap();
            ValueWrapper::IrValue(eq)
          }
        },
      },
      ast::Value::BinaryExp {
        operand_left,
        operand_right,
        operator,
      } => {
        let operand_left = operand_left.generate(ctx)?;
        let operand_right = operand_right.generate(ctx)?;
        match (operand_left, operand_right) {
          (ValueWrapper::Const(left), ValueWrapper::Const(right)) => match operator {
            ast::BinaryOperator::LogiOr => {
              ValueWrapper::Const(if left != 0 || right != 0 { 1 } else { 0 })
            }
            ast::BinaryOperator::LogiAnd => {
              ValueWrapper::Const(if left != 0 && right != 0 { 1 } else { 0 })
            }
            ast::BinaryOperator::Eq => ValueWrapper::Const(if left == right { 1 } else { 0 }),
            ast::BinaryOperator::Neq => ValueWrapper::Const(if left != right { 1 } else { 0 }),
            ast::BinaryOperator::Lt => ValueWrapper::Const(if left < right { 1 } else { 0 }),
            ast::BinaryOperator::Gt => ValueWrapper::Const(if left > right { 1 } else { 0 }),
            ast::BinaryOperator::Leq => ValueWrapper::Const(if left <= right { 1 } else { 0 }),
            ast::BinaryOperator::Geq => ValueWrapper::Const(if left >= right { 1 } else { 0 }),
            ast::BinaryOperator::Add => ValueWrapper::Const(left + right),
            ast::BinaryOperator::Sub => ValueWrapper::Const(left - right),
            ast::BinaryOperator::Mul => ValueWrapper::Const(left * right),
            ast::BinaryOperator::Div => ValueWrapper::Const(left / right),
            ast::BinaryOperator::Mod => ValueWrapper::Const(left % right),
          },
          (ValueWrapper::Const(left), ValueWrapper::IrValue(right)) => {
            let bb = ctx.basic_block.unwrap();
            let binary = match operator.try_into() {
              Ok(op) => {
                let left = ctx.dfg_mut().unwrap().new_value().integer(left);
                ctx.dfg_mut().unwrap().new_value().binary(op, left, right)
              }
              Err(BinaryOpError::LogiOr) => {
                if left != 0 {
                  return Ok(ValueWrapper::Const(1));
                } else {
                  let zero = ctx.dfg_mut().unwrap().new_value().integer(0);
                  ctx
                    .dfg_mut()
                    .unwrap()
                    .new_value()
                    .binary(ir::BinaryOp::NotEq, right, zero)
                }
              }
              Err(BinaryOpError::LogiAnd) => {
                if left == 0 {
                  return Ok(ValueWrapper::Const(0));
                } else {
                  let zero = ctx.dfg_mut().unwrap().new_value().integer(0);
                  ctx
                    .dfg_mut()
                    .unwrap()
                    .new_value()
                    .binary(ir::BinaryOp::NotEq, right, zero)
                }
              }
            };
            ctx
              .layout_mut()
              .unwrap()
              .bb_mut(bb)
              .insts_mut()
              .push_key_back(binary)
              .unwrap();
            ValueWrapper::IrValue(binary)
          }
          (ValueWrapper::IrValue(left), ValueWrapper::Const(right)) => {
            let bb = ctx.basic_block.unwrap();
            let binary = match operator.try_into() {
              Ok(op) => {
                let right = ctx.dfg_mut().unwrap().new_value().integer(right);
                ctx.dfg_mut().unwrap().new_value().binary(op, left, right)
              }
              Err(BinaryOpError::LogiOr) => {
                if right != 0 {
                  return Ok(ValueWrapper::Const(1));
                } else {
                  let zero = ctx.dfg_mut().unwrap().new_value().integer(0);
                  ctx
                    .dfg_mut()
                    .unwrap()
                    .new_value()
                    .binary(ir::BinaryOp::NotEq, left, zero)
                }
              }
              Err(BinaryOpError::LogiAnd) => {
                if right == 0 {
                  return Ok(ValueWrapper::Const(0));
                } else {
                  let zero = ctx.dfg_mut().unwrap().new_value().integer(0);
                  ctx
                    .dfg_mut()
                    .unwrap()
                    .new_value()
                    .binary(ir::BinaryOp::NotEq, left, zero)
                }
              }
            };
            ctx
              .layout_mut()
              .unwrap()
              .bb_mut(bb)
              .insts_mut()
              .push_key_back(binary)
              .unwrap();
            ValueWrapper::IrValue(binary)
          }
          (ValueWrapper::IrValue(left), ValueWrapper::IrValue(right)) => {
            let bb = ctx.basic_block.unwrap();
            let binary = match operator.try_into() {
              Ok(op) => ctx.dfg_mut().unwrap().new_value().binary(op, left, right),
              Err(BinaryOpError::LogiOr) => {
                let zero = ctx.dfg_mut().unwrap().new_value().integer(0);
                let neq_left_zero =
                  ctx
                    .dfg_mut()
                    .unwrap()
                    .new_value()
                    .binary(ir::BinaryOp::NotEq, left, zero);
                ctx
                  .layout_mut()
                  .unwrap()
                  .bb_mut(bb)
                  .insts_mut()
                  .push_key_back(neq_left_zero)
                  .unwrap();
                let neq_right_zero =
                  ctx
                    .dfg_mut()
                    .unwrap()
                    .new_value()
                    .binary(ir::BinaryOp::NotEq, right, zero);
                ctx
                  .layout_mut()
                  .unwrap()
                  .bb_mut(bb)
                  .insts_mut()
                  .push_key_back(neq_right_zero)
                  .unwrap();

                ctx.dfg_mut().unwrap().new_value().binary(
                  ir::BinaryOp::Or,
                  neq_left_zero,
                  neq_right_zero,
                )
              }
              Err(BinaryOpError::LogiAnd) => {
                let zero = ctx.dfg_mut().unwrap().new_value().integer(0);
                let neq_left_zero =
                  ctx
                    .dfg_mut()
                    .unwrap()
                    .new_value()
                    .binary(ir::BinaryOp::NotEq, left, zero);
                ctx
                  .layout_mut()
                  .unwrap()
                  .bb_mut(bb)
                  .insts_mut()
                  .push_key_back(neq_left_zero)
                  .unwrap();
                let neq_right_zero =
                  ctx
                    .dfg_mut()
                    .unwrap()
                    .new_value()
                    .binary(ir::BinaryOp::NotEq, right, zero);
                ctx
                  .layout_mut()
                  .unwrap()
                  .bb_mut(bb)
                  .insts_mut()
                  .push_key_back(neq_right_zero)
                  .unwrap();

                ctx.dfg_mut().unwrap().new_value().binary(
                  ir::BinaryOp::And,
                  neq_left_zero,
                  neq_right_zero,
                )
              }
            };
            ctx
              .layout_mut()
              .unwrap()
              .bb_mut(bb)
              .insts_mut()
              .push_key_back(binary)
              .unwrap();
            ValueWrapper::IrValue(binary)
          }
        }
      }
    };

    Ok(value)
  }
}
