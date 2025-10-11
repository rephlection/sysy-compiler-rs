use std::collections::HashMap;

use crate::Result;
use koopa::ir::{self, dfg::DataFlowGraph, layout::Layout};

pub struct Context {
  pub program: ir::Program,
  pub function: Option<ir::Function>,
  pub basic_block: Option<ir::BasicBlock>,
  pub sym_tab: HashMap<String, Symbol>,
}

impl Context {
  pub fn new() -> Self {
    Self {
      program: ir::Program::new(),
      function: None,
      basic_block: None,
      sym_tab: HashMap::new(),
    }
  }

  pub fn dfg_mut(&mut self) -> Option<&mut DataFlowGraph> {
    Some(self.program.func_mut(self.function?).dfg_mut())
  }

  pub fn layout_mut(&mut self) -> Option<&mut Layout> {
    Some(self.program.func_mut(self.function?).layout_mut())
  }

  pub fn add_symbol(&mut self, ident: &str, symbol: Symbol) -> Result<()> {
    self.sym_tab.insert(ident.to_string(), symbol);
    Ok(())
  }

  pub fn get_symbol(&mut self, ident: &str) -> Option<Symbol> {
    self.sym_tab.get(ident).cloned()
  }
}

#[derive(PartialEq, Clone)]
pub enum Symbol {
  Const(i32),
  Var(ir::Value),
}
