use koopa::ir::{self, TypeKind, ValueKind};

use context::Context;
use reg::RVReg;

pub mod context;
pub mod reg;

pub fn generate_riscv(program: &ir::Program) -> String {
  let mut ctx = Context::new(program);
  program.generate(&mut ctx);
  ctx.into_output()
}

trait RiscvGenerator {
  fn generate(&self, ctx: &mut Context);
}

impl RiscvGenerator for ir::Program {
  fn generate(&self, ctx: &mut Context) {
    if !self.inst_layout().is_empty() {
      ctx.asm_directive_data();
      for &global in self.inst_layout() {
        ctx.emit_global_alloc(global);
      }
    }
    ctx.asm_directive_text();
    for &func in self.func_layout() {
      func.generate(ctx);
    }
  }
}

impl RiscvGenerator for ir::Function {
  fn generate(&self, ctx: &mut Context) {
    let func_data = ctx.func_enter(*self);
    if func_data.layout().bbs().is_empty() {
      ctx.func_exit();
      return;
    }

    let func_name = ctx.func_name(*self);
    ctx.asm_directive_globl(func_name);
    ctx.asm_label(func_name);

    ctx.stack_alloc_frame();
    ctx.emit_prologue();

    let entry_bb = func_data.layout().entry_bb();
    for (&bb, bb_node) in func_data.layout().bbs() {
      if Some(bb) != entry_bb {
        let bb_label = ctx.label_bb(bb);
        ctx.asm_label(bb_label);
      }
      for (&inst, _) in bb_node.insts() {
        inst.generate(ctx);
      }
    }

    ctx.func_exit();
  }
}

impl RiscvGenerator for ir::Value {
  fn generate(&self, ctx: &mut Context) {
    let inst_data = ctx.func_data().dfg().value(*self);
    match inst_data.kind() {
      ValueKind::Integer(_)
      | ValueKind::ZeroInit(_)
      | ValueKind::Undef(_)
      | ValueKind::Aggregate(_)
      | ValueKind::FuncArgRef(_)
      | ValueKind::BlockArgRef(_)
      | ValueKind::GlobalAlloc(_) => {
        unreachable!("non-local/non-instruction value in basic block layout")
      }
      ValueKind::Alloc(_) => {}
      ValueKind::Load(load) => {
        if ctx.is_local_alloc(load.src()) {
          let src = ctx
            .stack_slot(load.src())
            .expect("load src has no stack slot");
          ctx.asm_lw_sp(RVReg::Tmp0, src);
        } else {
          ctx.emit_addr_of(load.src(), RVReg::Tmp1);
          ctx.asm_lw(RVReg::Tmp0, 0, RVReg::Tmp1);
        }
        let dest = ctx.stack_slot(*self).expect("load dest has no stack slot");
        ctx.asm_sw_sp(RVReg::Tmp0, dest);
      }
      ValueKind::Store(store) => {
        ctx.emit_load_val(store.value(), RVReg::Tmp0);
        if ctx.is_local_alloc(store.dest()) {
          let dest = ctx
            .stack_slot(store.dest())
            .expect("store dest has no stack slot");
          ctx.asm_sw_sp(RVReg::Tmp0, dest);
        } else {
          ctx.emit_addr_of(store.dest(), RVReg::Tmp1);
          ctx.asm_sw(RVReg::Tmp0, 0, RVReg::Tmp1);
        }
      }
      ValueKind::GetPtr(gp) => {
        ctx.emit_addr_of(gp.src(), RVReg::Tmp0);
        ctx.emit_load_val(gp.index(), RVReg::Tmp1);
        let stride = match ctx.val_type(gp.src()).kind() {
          TypeKind::Pointer(base) => base.size() as i32,
          other => unreachable!("getptr src must be pointer, got {other}"),
        };
        ctx.asm_li(RVReg::Tmp2, stride);
        ctx.asm_reg("mul", RVReg::Tmp1, RVReg::Tmp1, RVReg::Tmp2);
        ctx.asm_reg("add", RVReg::Tmp0, RVReg::Tmp0, RVReg::Tmp1);
        let dest = ctx.stack_slot(*self).expect("getptr dest has no stack slot");
        ctx.asm_sw_sp(RVReg::Tmp0, dest);
      }
      ValueKind::GetElemPtr(gep) => {
        ctx.emit_addr_of(gep.src(), RVReg::Tmp0);
        ctx.emit_load_val(gep.index(), RVReg::Tmp1);
        let stride = match ctx.val_type(gep.src()).kind() {
          TypeKind::Pointer(inner) => match inner.kind() {
            TypeKind::Array(base, _) => base.size() as i32,
            other => unreachable!("getelemptr src must point to array, got {other}"),
          },
          other => unreachable!("getelemptr src must be pointer, got {other}"),
        };
        ctx.asm_li(RVReg::Tmp2, stride);
        ctx.asm_reg("mul", RVReg::Tmp1, RVReg::Tmp1, RVReg::Tmp2);
        ctx.asm_reg("add", RVReg::Tmp0, RVReg::Tmp0, RVReg::Tmp1);
        let dest = ctx
          .stack_slot(*self)
          .expect("getelemptr dest has no stack slot");
        ctx.asm_sw_sp(RVReg::Tmp0, dest);
      }
      ValueKind::Binary(binary) => {
        ctx.emit_load_val(binary.lhs(), RVReg::Tmp0);
        ctx.emit_load_val(binary.rhs(), RVReg::Tmp1);

        let (rd, lhs, rhs) = (RVReg::Tmp0, RVReg::Tmp0, RVReg::Tmp1);
        match binary.op() {
          ir::BinaryOp::NotEq => {
            ctx.asm_reg("xor", rd, lhs, rhs);
            ctx.asm_unary("snez", rd, rd);
          }
          ir::BinaryOp::Eq => {
            ctx.asm_reg("xor", rd, lhs, rhs);
            ctx.asm_unary("seqz", rd, rd);
          }
          ir::BinaryOp::Gt => ctx.asm_reg("slt", rd, rhs, lhs),
          ir::BinaryOp::Lt => ctx.asm_reg("slt", rd, lhs, rhs),
          ir::BinaryOp::Ge => {
            ctx.asm_reg("slt", rd, lhs, rhs);
            ctx.asm_imm("xori", rd, rd, 1);
          }
          ir::BinaryOp::Le => {
            ctx.asm_reg("slt", rd, rhs, lhs);
            ctx.asm_imm("xori", rd, rd, 1);
          }
          ir::BinaryOp::Add => ctx.asm_reg("add", rd, lhs, rhs),
          ir::BinaryOp::Sub => ctx.asm_reg("sub", rd, lhs, rhs),
          ir::BinaryOp::Mul => ctx.asm_reg("mul", rd, lhs, rhs),
          ir::BinaryOp::Div => ctx.asm_reg("div", rd, lhs, rhs),
          ir::BinaryOp::Mod => ctx.asm_reg("rem", rd, lhs, rhs),
          ir::BinaryOp::And => ctx.asm_reg("and", rd, lhs, rhs),
          ir::BinaryOp::Or => ctx.asm_reg("or", rd, lhs, rhs),
          ir::BinaryOp::Xor => ctx.asm_reg("xor", rd, lhs, rhs),
          ir::BinaryOp::Shl => ctx.asm_reg("sll", rd, lhs, rhs),
          ir::BinaryOp::Shr => ctx.asm_reg("srl", rd, lhs, rhs),
          ir::BinaryOp::Sar => ctx.asm_reg("sra", rd, lhs, rhs),
        }

        let dest = ctx
          .stack_slot(*self)
          .expect("binary result has no stack slot");
        ctx.asm_sw_sp(rd, dest);
      }
      ValueKind::Branch(branch) => {
        ctx.emit_load_val(branch.cond(), RVReg::Tmp0);
        let true_bb_label = ctx.label_bb(branch.true_bb());
        let false_bb_label = ctx.label_bb(branch.false_bb());
        ctx.emit_branch(RVReg::Tmp0, true_bb_label, false_bb_label);
      }
      ValueKind::Jump(jump) => {
        let jump_target_label = ctx.label_bb(jump.target());
        ctx.asm_jump(jump_target_label);
      }
      ValueKind::Call(call) => {
        for (idx, &arg) in call.args().iter().enumerate() {
          if idx < 8 {
            ctx.emit_load_val(arg, RVReg::ARG_REGS[idx]);
          } else {
            ctx.emit_load_val(arg, RVReg::Tmp0);
            ctx.asm_sw_sp(RVReg::Tmp0, (idx - 8) as i32 * 4);
          }
        }
        ctx.asm_call(ctx.func_name(call.callee()));
        if !inst_data.ty().is_unit() {
          ctx.asm_sw_sp(
            RVReg::Arg0Ret,
            ctx.stack_slot(*self).expect("return value unallocated"),
          );
        }
      }
      ValueKind::Return(ret) => {
        if let Some(val) = ret.value() {
          ctx.emit_load_val(val, RVReg::Arg0Ret);
        }
        ctx.emit_epilogue();
      }
    }
  }
}
