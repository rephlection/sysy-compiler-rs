use std::collections::HashMap;
use std::collections::hash_map::Entry;

use crate::{Error, Result};
use koopa::ir::{self, builder_traits::*, dfg::DataFlowGraph, layout::Layout};

/// IR generation context for building a Koopa `Program`.
///
/// Method prefixes correspond directly to architectural layers:
/// - `scope_*`: lexical scope stack (frontend only).
/// - `symbol_*`: symbol table lookup/insertion (frontend only).
/// - `func_*`: function lifecycle in `program`.
/// - `global_*`: global variable allocations in `program`.
/// - `dfg_*`: DFG-only creation (entities/constants, not placed into Layout).
/// - `layout_*`: Layout-only placement (ordering BBs/instructions in CFG).
/// - `inst_*`: high-level instruction emission (DFG create + Layout insert).
pub struct Context {
  pub program: ir::Program,
  function: Option<ir::Function>,
  /// Currently open basic block cursor. `None` means the current block has already
  /// been terminated (`ret`/`br`/`jump`) and following statements are unreachable.
  basic_block: Option<ir::BasicBlock>,
  /// Stack of lexical scopes; index 0 is the global scope.
  sym_tabs: Vec<HashMap<String, Symbol>>,
  funcs: HashMap<String, ir::Function>,
  if_stmt_cnt: u32,
  while_stmt_cnt: u32,
  loop_targets: Vec<LoopTarget>,
}

#[derive(Clone, Copy)]
pub struct LoopTarget {
  pub cond_bb: ir::BasicBlock,
  pub end_bb: ir::BasicBlock,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Symbol {
  Const(i32),
  ConstArray(ir::Value),
  Var(ir::Value),
}

// ============================================================================
// Lifecycle, state & internal Koopa accessors
// ============================================================================

impl Context {
  pub fn new() -> Self {
    Self {
      program: ir::Program::new(),
      function: None,
      basic_block: None,
      sym_tabs: vec![HashMap::new()],
      funcs: HashMap::new(),
      if_stmt_cnt: 0,
      while_stmt_cnt: 0,
      loop_targets: vec![],
    }
  }

  /// Returns whether we are currently outside any function (at global scope).
  pub fn is_global(&self) -> bool {
    self.function.is_none()
  }

  /// Returns whether the current basic block is still open for emitting instructions.
  pub fn bb_is_active(&self) -> bool {
    self.basic_block.is_some()
  }

  fn dfg(&self) -> &DataFlowGraph {
    let func = self.function.expect("not in a function");
    self.program.func(func).dfg()
  }

  fn dfg_mut(&mut self) -> &mut DataFlowGraph {
    let func = self.function.expect("not in a function");
    self.program.func_mut(func).dfg_mut()
  }

  fn layout_mut(&mut self) -> &mut Layout {
    let func = self.function.expect("not in a function");
    self.program.func_mut(func).layout_mut()
  }

  pub fn next_if_stmt_id(&mut self) -> u32 {
    self.if_stmt_cnt += 1;
    self.if_stmt_cnt
  }

  pub fn next_while_stmt_id(&mut self) -> u32 {
    self.while_stmt_cnt += 1;
    self.while_stmt_cnt
  }
}

// ============================================================================
// `loop_*`: while loop targets context
// ============================================================================
impl Context {
  pub fn loop_in(&mut self, cond_bb: ir::BasicBlock, end_bb: ir::BasicBlock) {
    self.loop_targets.push(LoopTarget { cond_bb, end_bb });
  }

  pub fn loop_out(&mut self) {
    self.loop_targets.pop();
  }

  pub fn loop_current(&self) -> Option<LoopTarget> {
    self.loop_targets.last().copied()
  }
}

// ============================================================================
// `scope_*`: lexical scope stack
// ============================================================================

impl Context {
  pub fn scope_in(&mut self) {
    self.sym_tabs.push(HashMap::new());
  }

  pub fn scope_out(&mut self) {
    self.sym_tabs.pop();
  }
}

// ============================================================================
// `symbol_*`: lexical symbol table
// ============================================================================

impl Context {
  /// Registers a symbol in the innermost scope; errors on redefinition in the same scope.
  pub fn symbol_add(&mut self, ident: &str, symbol: Symbol) -> Result<()> {
    let tab = self
      .sym_tabs
      .last_mut()
      .expect("symbol table stack is empty");
    match tab.entry(ident.to_string()) {
      Entry::Occupied(_) => Err(Error::DuplicateSymbol(ident.to_string())),
      Entry::Vacant(e) => {
        e.insert(symbol);
        Ok(())
      }
    }
  }

  /// Looks up a symbol from innermost scope outward.
  pub fn symbol_get(&self, ident: &str) -> Option<Symbol> {
    for sym_tab in self.sym_tabs.iter().rev() {
      if let Some(&s) = sym_tab.get(ident) {
        return Some(s);
      }
    }
    None
  }
}

// ============================================================================
// `func_*`: function lifecycle
// ============================================================================

impl Context {
  /// Registers a new function in `program` and sets it as the active function.
  pub fn func_enter(
    &mut self,
    name: &str,
    params: Vec<(Option<String>, ir::Type)>,
    ret_ty: ir::Type,
  ) -> Result<ir::Function> {
    match self.funcs.entry(name.to_string()) {
      Entry::Occupied(_) => Err(Error::DuplicateSymbol(name.to_string()))?,
      Entry::Vacant(e) => {
        let func_data = ir::FunctionData::with_param_names(format!("@{name}"), params, ret_ty);
        let func = self.program.new_func(func_data);
        e.insert(func);
        self.function = Some(func);
        Ok(func)
      }
    }
  }

  pub fn func_decl(
    &mut self,
    name: &str,
    params_ty: Vec<ir::Type>,
    ret_ty: ir::Type,
  ) -> ir::Function {
    let func_data = ir::FunctionData::new_decl(format!("@{name}"), params_ty, ret_ty);
    let func = self.program.new_func(func_data);
    self.funcs.insert(name.to_string(), func);
    func
  }

  /// Leaves the current function, clearing both active function and basic block cursors.
  pub fn func_exit(&mut self) {
    self.function = None;
    self.basic_block = None;
  }

  pub fn func_get(&self, name: &str) -> Result<ir::Function> {
    self
      .funcs
      .get(name)
      .ok_or_else(|| Error::UndefinedSymbol(name.to_string()))
      .copied()
  }

  pub fn func_params(&self) -> Vec<ir::Value> {
    self
      .program
      .func(self.function.expect("not in a function"))
      .params()
      .to_vec()
  }
}

// ============================================================================
// `global_*`: global allocations in `program`
// ============================================================================

impl Context {
  pub fn global_val_int(&mut self, val: i32) -> ir::Value {
    self.program.new_value().integer(val)
  }

  pub fn global_val_zero(&mut self, ty: ir::Type) -> ir::Value {
    self.program.new_value().zero_init(ty)
  }

  pub fn global_val_aggregate(&mut self, elems: Vec<ir::Value>) -> ir::Value {
    self.program.new_value().aggregate(elems)
  }

  /// Allocates a global variable in `program` (automatically added to `inst_layout`).
  pub fn global_alloc(&mut self, init: ir::Value, name: Option<String>) -> ir::Value {
    let global = self.program.new_value().global_alloc(init);
    if let Some(name) = name {
      self.program.set_value_name(global, Some(name));
    }
    global
  }

  /// Allocates a global `i32` variable using `zeroinit` when `init == 0`.
  pub fn global_alloc_i32(&mut self, init: i32, name: Option<String>) -> ir::Value {
    let init_val = if init == 0 {
      self.global_val_zero(ir::Type::get_i32())
    } else {
      self.global_val_int(init)
    };
    self.global_alloc(init_val, name)
  }
}

// ============================================================================
// `dfg_*`: DFG-only creation & queries (never modifies Layout)
// ============================================================================

impl Context {
  /// Allocates a new basic block handle in DFG without placing it into Layout.
  pub fn dfg_bb_create(&mut self, name: Option<String>) -> ir::BasicBlock {
    self.dfg_mut().new_bb().basic_block(name)
  }

  /// Creates an `i32` constant value in DFG (constants never enter Layout).
  pub fn dfg_val_int(&mut self, val: i32) -> ir::Value {
    self.dfg_mut().new_value().integer(val)
  }

  pub fn dfg_bb_used_by_empty(&self, bb: ir::BasicBlock) -> bool {
    self.dfg().bb(bb).used_by().is_empty()
  }

  /// Returns the Koopa `Type` of any local or global `ir::Value`.
  pub fn dfg_val_type(&self, val: ir::Value) -> ir::Type {
    if val.is_global() {
      self.program.borrow_value(val).ty().clone()
    } else {
      self.dfg().value(val).ty().clone()
    }
  }
}

// ============================================================================
// `layout_*`: Layout-only placement & active BB cursor
// ============================================================================

impl Context {
  /// Appends `bb` to the function's Layout and sets it as the active basic block.
  pub fn layout_bb_enter(&mut self, bb: ir::BasicBlock) {
    self
      .layout_mut()
      .bbs_mut()
      .push_key_back(bb)
      .expect("duplicate basic block in layout");
    self.basic_block = Some(bb);
  }

  /// Appends an already-created instruction to the end of the active basic block.
  fn layout_inst_push(&mut self, inst: ir::Value) -> ir::Value {
    let bb = self.basic_block.expect("no active basic block");
    self
      .layout_mut()
      .bb_mut(bb)
      .insts_mut()
      .push_key_back(inst)
      .expect("duplicate instruction in basic block");
    inst
  }

  /// Appends a terminator instruction (`ret`/`br`/`jump`) and closes the active block.
  fn layout_inst_terminate(&mut self, inst: ir::Value) {
    self.layout_inst_push(inst);
    self.basic_block = None;
  }
}

// ============================================================================
// `inst_*`: high-level instruction emission (DFG create + Layout insert)
// ============================================================================

impl Context {
  /// Allocates a local stack slot at the front of `%entry` so it dominates every block
  /// and is never re-executed inside loops.
  pub fn inst_alloc(&mut self, ty: ir::Type, name: Option<String>) -> ir::Value {
    let inst = self.dfg_mut().new_value().alloc(ty);
    if let Some(name) = name {
      self.dfg_mut().set_value_name(inst, Some(name));
    }
    let entry = self
      .layout_mut()
      .entry_bb()
      .expect("function has no entry bb");
    self
      .layout_mut()
      .bb_mut(entry)
      .insts_mut()
      .push_key_front(inst) // THIS IS CRUCIAL
      .expect("duplicate alloc in entry bb");
    inst
  }

  pub fn inst_load(&mut self, src: ir::Value) -> ir::Value {
    let inst = self.dfg_mut().new_value().load(src);
    self.layout_inst_push(inst)
  }

  pub fn inst_store(&mut self, value: ir::Value, dest: ir::Value) {
    let inst = self.dfg_mut().new_value().store(value, dest);
    self.layout_inst_push(inst);
  }

  pub fn inst_binary(&mut self, op: ir::BinaryOp, lhs: ir::Value, rhs: ir::Value) -> ir::Value {
    let inst = self.dfg_mut().new_value().binary(op, lhs, rhs);
    self.layout_inst_push(inst)
  }

  pub fn inst_ret(&mut self, value: Option<ir::Value>) {
    let inst = self.dfg_mut().new_value().ret(value);
    self.layout_inst_terminate(inst);
  }

  // branch condition: cond eq.not 0
  pub fn inst_branch(
    &mut self,
    cond: ir::Value,
    true_bb: ir::BasicBlock,
    false_bb: ir::BasicBlock,
  ) {
    let inst = self.dfg_mut().new_value().branch(cond, true_bb, false_bb);
    self.layout_inst_terminate(inst);
  }

  pub fn inst_jump(&mut self, target: ir::BasicBlock) {
    let inst = self.dfg_mut().new_value().jump(target);
    self.layout_inst_terminate(inst);
  }

  pub fn inst_call(&mut self, callee: ir::Function, args: Vec<ir::Value>) -> ir::Value {
    let inst = self.dfg_mut().new_value().call(callee, args);
    self.layout_inst_push(inst)
  }

  pub fn inst_get_ptr(&mut self, src: ir::Value, index: ir::Value) -> ir::Value {
    let inst = self.dfg_mut().new_value().get_ptr(src, index);
    self.layout_inst_push(inst)
  }

  pub fn inst_get_elem_ptr(&mut self, src: ir::Value, index: ir::Value) -> ir::Value {
    let inst = self.dfg_mut().new_value().get_elem_ptr(src, index);
    self.layout_inst_push(inst)
  }
}
