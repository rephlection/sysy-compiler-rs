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

    // stmt as value
    let ret_val = self.block.stmt.const_exp;
    let ret_val = program
      .func_mut(func)
      .dfg_mut()
      .new_value()
      .integer(ret_val);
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

    Ok(())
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
