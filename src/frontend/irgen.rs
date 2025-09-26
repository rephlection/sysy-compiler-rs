use std::collections::HashMap;

use super::ast;
use crate::Result;
use koopa::ir::{
  self,
  builder::{BasicBlockBuilder, LocalInstBuilder, ValueBuilder},
};

pub fn generate_koopa(ast: &ast::CompUnit) -> Result<ir::Program> {
  let mut program = ir::Program::new();
  ast.generate(&mut program)?;
  Ok(program)
}

trait KoopaGenerator {
  fn generate(&self, program: &mut ir::Program) -> Result<()>;
}

impl KoopaGenerator for ast::CompUnit {
  fn generate(&self, program: &mut ir::Program) -> Result<()> {
    self.func_def.generate(program)
  }
}

impl KoopaGenerator for ast::FuncDef {
  fn generate(&self, program: &mut ir::Program) -> Result<()> {
    // create function in program
    let func_type = match self.func_type {
      ast::FuncType::Int => ir::Type::get_i32(),
    };
    let function_data = ir::FunctionData::new(format!("@{}", self.ident), Vec::new(), func_type);
    let func = program.new_func(function_data);

    // create entry bb in program
    let entry = program
      .func_mut(func)
      .dfg_mut()
      .new_bb()
      .basic_block(Some("%entry".into())); // also format! or to_string
    program
      .func_mut(func)
      .layout_mut()
      .bbs_mut()
      .push_key_back(entry)
      .unwrap();

    let mut sym_tab = HashMap::new();

    for block_item in &self.block.block_items {
      match block_item {
        ast::BlockItem::Decl(decl) => match decl.const_decl.b_type {
          ast::BType::Int => {
            for const_def in &decl.const_decl.const_defs {
              if let Some(init_val) = get_const_val(&sym_tab, &const_def.const_init_val) {
                sym_tab.insert(const_def.ident.to_string(), init_val); // &string(&str) -> .to_string()
              } else {
                dbg!("Unresolved Const Init Val");
              }
            }
          }
        },
        ast::BlockItem::Stmt(stmt) => {
          if let Some(ret_val) = get_const_val(&sym_tab, &stmt.exp) {
            let ret_val = program
              .func_mut(func)
              .dfg_mut()
              .new_value()
              .integer(ret_val);
            // stmt as value
            let ret_stmt = program
              .func_mut(func)
              .dfg_mut()
              .new_value()
              .ret(Some(ret_val));
            // add value to entry bb
            program
              .func_mut(func)
              .layout_mut()
              .bb_mut(entry)
              .insts_mut()
              .push_key_back(ret_stmt)
              .unwrap();
          } else {
            dbg!("Unresolved const value");
          }
        }
      }
    }

    Ok(())
  }
}

fn get_const_val(sym_tab: &HashMap<String, i32>, value: &ast::Value) -> Option<i32> {
  match value {
    ast::Value::ConstExp(val) => Some(*val),
    ast::Value::LVal { ident } => match sym_tab.get(ident) {
      Some(val) => Some(*val),
      None => None,
    },
    ast::Value::BinaryExp {
      operand_left,
      operand_right,
      operator,
    } => {
      let left = get_const_val(sym_tab, &operand_left);
      let right = get_const_val(sym_tab, &operand_right);
      if let (Some(left), Some(right)) = (left, right) {
        match operator {
          ast::BinaryOperator::LogiOr => {
            if left != 0 || right != 0 {
              Some(1)
            } else {
              Some(0)
            }
          }
          ast::BinaryOperator::LogiAnd => {
            if left != 0 && right != 0 {
              Some(1)
            } else {
              Some(0)
            }
          }
          ast::BinaryOperator::Eq => {
            if left == right {
              Some(1)
            } else {
              Some(0)
            }
          }
          ast::BinaryOperator::Neq => {
            if left != right {
              Some(1)
            } else {
              Some(0)
            }
          }
          ast::BinaryOperator::Lt => {
            if left < right {
              Some(1)
            } else {
              Some(0)
            }
          }
          ast::BinaryOperator::Gt => {
            if left > right {
              Some(1)
            } else {
              Some(0)
            }
          }
          ast::BinaryOperator::Leq => {
            if left <= right {
              Some(1)
            } else {
              Some(0)
            }
          }
          ast::BinaryOperator::Geq => {
            if left >= right {
              Some(1)
            } else {
              Some(0)
            }
          }
          ast::BinaryOperator::Add => Some(left + right),
          ast::BinaryOperator::Sub => Some(left - right),
          ast::BinaryOperator::Mul => Some(left * right),
          ast::BinaryOperator::Div => Some(left / right),
          ast::BinaryOperator::Mod => Some(left % right),
        }
      } else {
        None
      }
    }
    ast::Value::UnaryExp { operand, operator } => {
      let operand = get_const_val(sym_tab, &operand);
      if let Some(operand) = operand {
        match operator {
          ast::UnaryOperator::Add => Some(operand),
          ast::UnaryOperator::Sub => Some(-operand),
          ast::UnaryOperator::LogiNot => {
            if operand == 0 {
              Some(1)
            } else {
              Some(0)
            }
          }
        }
      } else {
        None
      }
    }
  }
}

// impl KoopaGenerator for Block {
//     fn generate(&self, program: &mut ir::Program) -> Result<()> {
//     }
// }

// impl KoopaGenerator for Stmt {
//     fn generate(&self, program: &mut ir::Program) -> Result<()> {
//     }
// }
