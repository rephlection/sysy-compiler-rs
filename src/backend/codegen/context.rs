use std::collections::HashMap;

use koopa::ir;

pub struct Context<'c> {
  pub code: Vec<String>,
  pub program: &'c ir::Program,
  pub func_data: Option<&'c ir::FunctionData>,
  pub stack: HashMap<ir::Value, i32>,
  pub is_return_val: bool,
  pub reg: i32,
}

impl<'c> Context<'c> {
  pub fn new(program: &'c ir::Program) -> Self {
    Self {
      code: vec![],
      program: program,
      func_data: None,
      stack: HashMap::new(),
      is_return_val: false,
      reg: 0,
    }
  }
}
