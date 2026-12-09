use std::cmp::max;
use std::collections::HashMap;
use std::fmt::{self, Write};

use koopa::ir::{self, TypeKind, ValueKind};

use super::reg::RVReg;

/// RISC-V codegen context for lowering a Koopa `Program` to RV32IM assembly.
///
/// Method prefixes separate abstraction layers (mirroring `irgen::context`):
/// - `func_*`: active function lifecycle.
/// - `stack_*`: Koopa `Value` -> stack frame slot layout.
/// - `asm_*`: pure RV32IM assembly/directive emission (registers & immediates only; no IR queries).
/// - `emit_*`: high-level Koopa/ABI emission combining IR/stack state with `asm_*` primitives.
pub struct Context<'c> {
  out: String,
  program: &'c ir::Program,
  func_data: Option<&'c ir::FunctionData>,
  has_call: bool,
  stack: HashMap<ir::Value, i32>,
  stack_size: i32,
  // store IDs instead of full labels to avoid struct borrow conflict
  bb_labels: HashMap<ir::BasicBlock, BbLabel>,
  next_bb_id: u32,
}

// ============================================================================
// Lifecycle & internal helpers
// ============================================================================

impl<'c> Context<'c> {
  pub fn new(program: &'c ir::Program) -> Self {
    Self {
      out: String::new(),
      program,
      func_data: None,
      has_call: false,
      stack: HashMap::new(),
      stack_size: 0,
      bb_labels: HashMap::new(),
      next_bb_id: 0,
    }
  }

  pub fn into_output(self) -> String {
    self.out
  }

  pub fn func_data(&self) -> &'c ir::FunctionData {
    self.func_data.expect("not in a function")
  }

  pub fn val_type(&self, val: ir::Value) -> ir::Type {
    if val.is_global() {
      self.program.borrow_value(val).ty().clone()
    } else {
      self.func_data().dfg().value(val).ty().clone()
    }
  }

  pub fn is_local_alloc(&self, val: ir::Value) -> bool {
    !val.is_global() && matches!(self.func_data().dfg().value(val).kind(), ValueKind::Alloc(_))
  }
}

// ============================================================================
// `label_*`: target label management
// ============================================================================
#[derive(Clone, Copy)]
pub struct BbLabel(u32);

impl fmt::Display for BbLabel {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, ".L_bb_{}", self.0)
  }
}

impl<'c> Context<'c> {
  pub fn label_local(&mut self) -> BbLabel {
    let label = BbLabel(self.next_bb_id);
    self.next_bb_id += 1;
    label
  }

  pub fn label_bb(&mut self, bb: ir::BasicBlock) -> BbLabel {
    *self.bb_labels.entry(bb).or_insert_with(|| {
      let bb_label = BbLabel(self.next_bb_id);
      self.next_bb_id += 1;
      bb_label
    })
  }
}

// ============================================================================
// `func_*`: active function lifecycle
// ============================================================================

impl<'c> Context<'c> {
  pub fn func_enter(&mut self, func: ir::Function) -> &'c ir::FunctionData {
    let data = self.program.func(func);
    self.func_data = Some(data);
    self.has_call = false;
    self.stack.clear();
    self.stack_size = 0;
    data
  }

  pub fn func_exit(&mut self) {
    self.func_data = None;
    self.has_call = false;
    self.stack.clear();
    self.stack_size = 0;
    self.bb_labels.clear(); // DO NOT reset next_bb_id!
  }

  pub fn func_name(&self, func: ir::Function) -> &'c str {
    // Avoid `str::trim_prefix`, which is unavailable in the Rust 1.89 grading toolchain.
    self.program.func(func).name().trim_start_matches('@')
  }
}

// ============================================================================
// `stack_*`: stack frame layout & slot lookup
// ============================================================================

impl<'c> Context<'c> {
  /// Scans all instructions in the current function and assigns stack slots to
  /// every non-unit instruction (pointee size for `alloc`, 4 bytes for scalars/pointers),
  /// aligning total frame size to 16 bytes.
  pub fn stack_alloc_frame(&mut self) {
    let func_data = self.func_data();

    let mut has_call = false;
    let mut max_call_args = 0;

    for (_, bb_node) in func_data.layout().bbs() {
      for (&inst, _) in bb_node.insts() {
        let inst_data = func_data.dfg().value(inst);
        if let ValueKind::Call(call) = inst_data.kind() {
          has_call = true;
          max_call_args = max(max_call_args, call.args().len());
        }
      }
    }
    self.has_call = has_call;
    let arg_area = max_call_args.saturating_sub(8) as i32 * 4;

    let mut offset = arg_area;
    for (_, bb_node) in func_data.layout().bbs() {
      for (&inst, _) in bb_node.insts() {
        let inst_data = func_data.dfg().value(inst);
        if !inst_data.ty().is_unit() {
          self.stack.insert(inst, offset);
          let size = match inst_data.kind() {
            ValueKind::Alloc(_) => match inst_data.ty().kind() {
              TypeKind::Pointer(inner) => inner.size() as i32,
              other => unreachable!("alloc must have pointer type, got {other}"),
            },
            _ => 4,
          };
          offset += size;
        }
      }
    }

    let total = offset + if has_call { 4 } else { 0 };
    self.stack_size = (total + 15) & !15;
  }

  pub fn stack_slot(&self, val: ir::Value) -> Option<i32> {
    self.stack.get(&val).copied()
  }
}

// ============================================================================
// `asm_*`: pure RV32IM directives, labels & instructions (no IR knowledge)
// ============================================================================

impl<'c> Context<'c> {
  pub fn asm_directive_data(&mut self) {
    writeln!(self.out, "\t.data").unwrap();
  }

  pub fn asm_directive_text(&mut self) {
    writeln!(self.out, "\t.text").unwrap();
  }

  pub fn asm_directive_globl(&mut self, symbol: &str) {
    writeln!(self.out, "\t.globl {symbol}").unwrap();
  }

  pub fn asm_word(&mut self, val: i32) {
    writeln!(self.out, "\t.word {val}").unwrap();
  }

  pub fn asm_zero(&mut self, bytes: usize) {
    writeln!(self.out, "\t.zero {bytes}").unwrap();
  }

  pub fn asm_la(&mut self, rd: RVReg, symbol: impl fmt::Display) {
    writeln!(self.out, "\tla\t{rd}, {symbol}").unwrap();
  }

  pub fn asm_label(&mut self, label: impl fmt::Display) {
    writeln!(self.out, "{label}:").unwrap();
  }

  pub fn asm_li(&mut self, rd: RVReg, imm: i32) {
    writeln!(self.out, "\tli\t{rd}, {imm}").unwrap();
  }

  /// Emits `addi rd, rs, imm`, falling back to `li t2, imm; add rd, rs, t2`
  /// when `imm` overflows the 12-bit signed range `[-2048, 2047]`.
  pub fn asm_addi(&mut self, rd: RVReg, rs: RVReg, imm: i32) {
    if (-2048..=2047).contains(&imm) {
      writeln!(self.out, "\taddi\t{rd}, {rs}, {imm}").unwrap();
    } else {
      self.asm_li(RVReg::Tmp2, imm);
      self.asm_reg("add", rd, rs, RVReg::Tmp2);
    }
  }

  pub fn asm_lw(&mut self, rd: RVReg, offset: i32, base: RVReg) {
    writeln!(self.out, "\tlw\t{rd}, {offset}({base})").unwrap();
  }

  pub fn asm_sw(&mut self, rs: RVReg, offset: i32, base: RVReg) {
    writeln!(self.out, "\tsw\t{rs}, {offset}({base})").unwrap();
  }

  /// Loads a word from `offset(sp)`, handling offsets outside `[-2048, 2047]` via `t2`.
  pub fn asm_lw_sp(&mut self, rd: RVReg, offset: i32) {
    let (base, off) = self.asm_sp_addr(offset);
    self.asm_lw(rd, off, base);
  }

  /// Stores a word to `offset(sp)`, handling offsets outside `[-2048, 2047]` via `t2`.
  pub fn asm_sw_sp(&mut self, rs: RVReg, offset: i32) {
    let (base, off) = self.asm_sp_addr(offset);
    self.asm_sw(rs, off, base);
  }

  pub fn asm_reg(&mut self, op: &str, rd: RVReg, rs1: RVReg, rs2: RVReg) {
    writeln!(self.out, "\t{op}\t{rd}, {rs1}, {rs2}").unwrap();
  }

  pub fn asm_imm(&mut self, op: &str, rd: RVReg, rs: RVReg, imm: i32) {
    writeln!(self.out, "\t{op}\t{rd}, {rs}, {imm}").unwrap();
  }

  pub fn asm_unary(&mut self, op: &str, rd: RVReg, rs: RVReg) {
    writeln!(self.out, "\t{op}\t{rd}, {rs}").unwrap();
  }

  pub fn asm_ret(&mut self) {
    writeln!(self.out, "\tret").unwrap();
  }

  pub fn asm_beqz(&mut self, reg: RVReg, target: impl fmt::Display) {
    writeln!(self.out, "\tbeqz\t{reg}, {target}").unwrap();
  }

  pub fn asm_bnez(&mut self, reg: RVReg, target: impl fmt::Display) {
    writeln!(self.out, "\tbnez\t{reg}, {target}").unwrap();
  }

  pub fn asm_jump(&mut self, target: impl fmt::Display) {
    writeln!(self.out, "\tj\t{target}").unwrap();
  }

  pub fn asm_mv(&mut self, rd: RVReg, rs: RVReg) {
    writeln!(self.out, "\tmv\t{rd}, {rs}").unwrap();
  }

  pub fn asm_call(&mut self, callee: impl fmt::Display) {
    writeln!(self.out, "\tcall\t{callee}").unwrap();
  }

  /// Resolves a `sp`-relative offset into `(base_reg, imm12)`, materializing
  /// out-of-range offsets into `t2`.
  fn asm_sp_addr(&mut self, offset: i32) -> (RVReg, i32) {
    if (-2048..=2047).contains(&offset) {
      (RVReg::StackPtr, offset)
    } else {
      self.asm_li(RVReg::Tmp2, offset);
      self.asm_reg("add", RVReg::Tmp2, RVReg::StackPtr, RVReg::Tmp2);
      (RVReg::Tmp2, 0)
    }
  }
}

// ============================================================================
// `emit_*`: high-level Koopa / ABI emission (bridges IR & stack with `asm_*`)
// ============================================================================

impl<'c> Context<'c> {
  /// Emits `.globl`, label, and `.word`/`.zero` initializer data for a `GlobalAlloc`.
  pub fn emit_global_alloc(&mut self, global: ir::Value) {
    let (name, init) = {
      let data = self.program.borrow_value(global);
      let name = data
        .name()
        .as_deref()
        .expect("global alloc must be named")
        .trim_start_matches('@')
        .to_string();
      let init = match data.kind() {
        ValueKind::GlobalAlloc(alloc) => alloc.init(),
        other => unreachable!("expected GlobalAlloc, got {other:?}"),
      };
      (name, init)
    };

    self.asm_directive_globl(&name);
    self.asm_label(&name);
    self.emit_global_init(init);
  }

  fn emit_global_init(&mut self, init: ir::Value) {
    enum InitKind {
      Int(i32),
      Zero(usize),
      Agg(Vec<ir::Value>),
    }

    let kind = {
      let data = self.program.borrow_value(init);
      match data.kind() {
        ValueKind::Integer(int) => InitKind::Int(int.value()),
        ValueKind::ZeroInit(_) => InitKind::Zero(data.ty().size()),
        ValueKind::Aggregate(agg) => InitKind::Agg(agg.elems().to_vec()),
        other => unreachable!("unexpected global initializer: {other:?}"),
      }
    };

    match kind {
      InitKind::Int(val) => self.asm_word(val),
      InitKind::Zero(bytes) => self.asm_zero(bytes),
      InitKind::Agg(elems) => {
        for elem in elems {
          self.emit_global_init(elem);
        }
      }
    }
  }

  /// Loads the address represented by a pointer `Value` into `rd`:
  /// - global symbol: `la rd, name`
  /// - local `alloc`: `sp + slot` (the slot holds the object itself)
  /// - computed/loaded pointer (`getelemptr`, `getptr`, `load`, etc.): loads the pointer from its slot
  pub fn emit_addr_of(&mut self, ptr: ir::Value, rd: RVReg) {
    if ptr.is_global() {
      self.emit_la_global(rd, ptr);
    } else if self.is_local_alloc(ptr) {
      let slot = self.stack_slot(ptr).expect("alloc has no stack slot");
      self.asm_addi(rd, RVReg::StackPtr, slot);
    } else {
      self.emit_load_val(ptr, rd);
    }
  }

  /// Loads the address of a global variable into `rd` via `la` (zero allocation via disjoint borrows).
  pub fn emit_la_global(&mut self, rd: RVReg, global: ir::Value) {
    let data = self.program.borrow_value(global);
    let name = data
      .name()
      .as_deref()
      .expect("global value must be named")
      .trim_start_matches('@');
    writeln!(self.out, "\tla\t{rd}, {name}").unwrap();
  }

  /// Loads any Koopa `Value` (integer constant or stack-allocated result) into `rd`.
  pub fn emit_load_val(&mut self, val: ir::Value, rd: RVReg) {
    let val_data = self.func_data().dfg().value(val);
    match val_data.kind() {
      ValueKind::Integer(int) => self.asm_li(rd, int.value()),
      ValueKind::FuncArgRef(func_arg_ref) => {
        let idx = func_arg_ref.index();
        if idx < 8 {
          self.asm_mv(rd, RVReg::ARG_REGS[idx]);
        } else {
          self.asm_lw_sp(rd, self.stack_size + (idx - 8) as i32 * 4);
        }
      }
      _ => {
        let offset = self.stack_slot(val).expect("value has no stack slot");
        self.asm_lw_sp(rd, offset);
      }
    }
  }

  /// Emits a long-range conditional branch (`beqz reg, skip; j true; skip: j false`).
  ///
  /// RV32I B-type branches (`bnez`/`beqz`) only encode a 13-bit signed offset (+-4KB),
  /// which overflows in large functions. Inverting the condition to skip a single `j`
  /// keeps `beqz` at an 8-byte offset while both real targets use J-type `j` (+-1MB).
  pub fn emit_branch(
    &mut self,
    reg: RVReg,
    true_target: impl fmt::Display,
    false_target: impl fmt::Display,
  ) {
    let skip = self.label_local();
    self.asm_beqz(reg, skip); // if reg == 0, skip over `j true_target` (always 8 bytes)
    self.asm_jump(true_target); // reg != 0 -> jump to true_target (+-1MB)
    self.asm_label(skip);
    self.asm_jump(false_target); // reg == 0 -> jump to false_target (+-1MB)
  }

  pub fn emit_prologue(&mut self) {
    if self.stack_size > 0 {
      self.asm_addi(RVReg::StackPtr, RVReg::StackPtr, -self.stack_size);
    }
    if self.has_call {
      self.asm_sw_sp(RVReg::ReturnAddr, self.stack_size - 4);
    }
  }

  pub fn emit_epilogue(&mut self) {
    if self.has_call {
      self.asm_lw_sp(RVReg::ReturnAddr, self.stack_size - 4);
    }
    if self.stack_size > 0 {
      self.asm_addi(RVReg::StackPtr, RVReg::StackPtr, self.stack_size);
    }
    self.asm_ret();
  }
}
