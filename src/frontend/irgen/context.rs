use std::collections::HashMap;

use crate::{Error, Result};
use koopa::ir::{self, dfg::DataFlowGraph, layout::Layout};

pub struct Context {
  pub program: ir::Program,
  pub function: Option<ir::Function>,
  pub basic_block: Option<ir::BasicBlock>,
  pub sym_tabs: Vec<HashMap<String, Symbol>>,
}

impl Context {
  pub fn new() -> Self {
    Self {
      program: ir::Program::new(),
      function: None,
      basic_block: None,
      sym_tabs: vec![HashMap::new()],
    }
  }

  pub fn enter_block(&mut self) {
    self.sym_tabs.push(HashMap::new());
  }

  pub fn exit_block(&mut self) {
    self.sym_tabs.pop();
  }

  pub fn dfg_mut(&mut self) -> Option<&mut DataFlowGraph> {
    Some(self.program.func_mut(self.function?).dfg_mut())
  }

  pub fn layout_mut(&mut self) -> Option<&mut Layout> {
    Some(self.program.func_mut(self.function?).layout_mut())
  }

  pub fn add_symbol(&mut self, ident: &str, symbol: Symbol) -> Result<()> {
    if self
      .sym_tabs
      .last_mut()
      .ok_or(Error::Other("SymTabs Empty".to_string()))?
      .get(ident)
      .is_some()
    {
      return Err(Error::Other(
        "Multiple definition in same block".to_string(),
      ));
    }

    self
      .sym_tabs
      .last_mut()
      .ok_or(Error::Other("SymTabs Empty".to_string()))?
      .insert(ident.to_string(), symbol);
    Ok(())
  }

  pub fn get_symbol(&mut self, ident: &str) -> Option<&Symbol> {
    for sym_tab in self.sym_tabs.iter_mut().rev() {
      if let Some(s) = sym_tab.get(ident) {
        return Some(s);
      }
    }
    None
  }
}

#[derive(PartialEq, Clone)]
pub enum Symbol {
  Const(i32),
  Var(ir::Value),
}
