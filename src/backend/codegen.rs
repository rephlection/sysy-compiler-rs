use std::collections::HashMap;

use crate::{Error, Result};
use koopa::ir::{self, ValueKind};

pub mod context;
pub mod reg;

pub fn generate_riscv(program: &ir::Program) -> Result<Vec<String>> {
  let mut ctx = context::Context::new(program);
  program.generate(&mut ctx)?;
  Ok(ctx.code)
}

trait RiscvGenerator {
  fn generate(&self, ctx: &mut context::Context) -> Result<()>;
}

impl RiscvGenerator for ir::Program {
  fn generate(&self, ctx: &mut context::Context) -> Result<()> {
    let code = &mut ctx.code;
    code.push(format!("\t.text"));
    for &func in self.func_layout() {
      func.generate(ctx)?;
    }
    Ok(())
  }
}

impl RiscvGenerator for ir::Function {
  fn generate(&self, ctx: &mut context::Context) -> Result<()> {
    let code = &mut ctx.code;
    let func_data = ctx.program.func(*self);

    ctx.func_data = Some(func_data);

    let func_name: String = func_data.name().chars().skip(1).collect();
    code.push(format!("\t.globl {}", func_name));

    ctx.stack = HashMap::new();
    let mut stack_space = 0;
    for (&bb, bb_node) in func_data.layout().bbs() {
      let code = &mut ctx.code;
      let bb_data = func_data.dfg().bb(bb);

      if let Some(name) = bb_data.name() {
        if name == "%entry" {
          code.push(format!("{}:", func_name));
        }
      }

      for (&inst, _) in bb_node.insts() {
        let inst_data = ctx
          .func_data
          .ok_or(Error::Other("FunctionData not found".to_string()))?
          .dfg()
          .value(inst);
        match inst_data.kind() {
          ValueKind::Integer(_) => {}
          // ValueKind::ZeroInit(zero_init) => todo!(),
          // ValueKind::Undef(undef) => todo!(),
          // ValueKind::Aggregate(aggregate) => todo!(),
          // ValueKind::FuncArgRef(func_arg_ref) => todo!(),
          // ValueKind::BlockArgRef(block_arg_ref) => todo!(),
          ValueKind::Alloc(_) => {
            ctx.stack.insert(inst, stack_space);
            stack_space += 4;
          }
          // ValueKind::GlobalAlloc(global_alloc) => todo!(),
          ValueKind::Load(_) => {
            ctx.stack.insert(inst, stack_space);
            stack_space += 4;
          }
          ValueKind::Store(_) => {}
          // ValueKind::GetPtr(get_ptr) => todo!(),
          // ValueKind::GetElemPtr(get_elem_ptr) => todo!(),
          ValueKind::Binary(_) => {
            ctx.stack.insert(inst, stack_space);
            stack_space += 4;
          }
          // ValueKind::Branch(branch) => todo!(),
          // ValueKind::Jump(jump) => todo!(),
          // ValueKind::Call(call) => todo!(),
          ValueKind::Return(_) => {}
          _ => unreachable!(),
        }
      }
    }
    stack_space = (stack_space + 15) & !15;
    let addi_imm_max = 1 << 11;
    let code = &mut ctx.code;
    if -stack_space >= addi_imm_max || -stack_space < -addi_imm_max {
      code.push(format!("\tli\tt0,\t{}", -stack_space));
      code.push(format!("\tadd\tsp,\tsp,\tt0"));
    } else {
      code.push(format!("\taddi\tsp,\tsp,\t{}", -stack_space));
    }

    for (_, bb_node) in func_data.layout().bbs() {
      for (&inst, _) in bb_node.insts() {
        inst.generate(ctx)?;
      }
    }

    let code = &mut ctx.code;
    if stack_space >= addi_imm_max || stack_space < -addi_imm_max {
      code.push(format!("\tli\tt0,\t{}", stack_space));
      code.push(format!("\tadd\tsp,\tsp,\tt0"));
    } else {
      code.push(format!("\taddi\tsp,\tsp,\t{}", stack_space));
    }
    ctx.code.push(format!("\tret"));

    Ok(())
  }
}

impl RiscvGenerator for ir::Value {
  fn generate(&self, ctx: &mut context::Context) -> Result<()> {
    let inst_data = ctx
      .func_data
      .ok_or(Error::Other("FunctionData not found".to_string()))?
      .dfg()
      .value(*self);
    match inst_data.kind() {
      ValueKind::Integer(int) => {
        ctx.code.push(format!(
          "\tli\t{},\t{}",
          if ctx.is_return_val {
            "a0".to_string()
          } else {
            format!("t{}", ctx.reg)
          },
          int.value()
        ));
      }
      // ValueKind::ZeroInit(zero_init) => todo!(),
      // ValueKind::Undef(undef) => todo!(),
      // ValueKind::Aggregate(aggregate) => todo!(),
      // ValueKind::FuncArgRef(func_arg_ref) => todo!(),
      // ValueKind::BlockArgRef(block_arg_ref) => todo!(),
      ValueKind::Alloc(_) => {}
      // ValueKind::GlobalAlloc(global_alloc) => todo!(),
      ValueKind::Load(load) => {
        ctx.code.push(format!(
          "\tlw\tt0,\t{}(sp)",
          ctx
            .stack
            .get(&load.src())
            .ok_or(Error::Other("Unallocated".to_string()))?
        ));
        ctx.code.push(format!(
          "\tsw\tt0,\t{}(sp)",
          ctx
            .stack
            .get(self)
            .ok_or(Error::Other("Unallocated".to_string()))?
        ));
      }
      ValueKind::Store(store) => {
        match ctx.stack.get(&store.value()) {
          Some(offset) => ctx.code.push(format!("\tlw\tt0,\t{}(sp)", offset)),
          None => store.value().generate(ctx)?,
        }
        ctx.code.push(format!(
          "\tsw\tt0,\t{}(sp)",
          ctx
            .stack
            .get(&store.dest())
            .ok_or(Error::Other("Unallocated".to_string()))?
        ));
      }
      // ValueKind::GetPtr(get_ptr) => todo!(),
      // ValueKind::GetElemPtr(get_elem_ptr) => todo!(),
      ValueKind::Binary(binary) => {
        match ctx.stack.get(&binary.lhs()) {
          Some(offset) => ctx.code.push(format!("\tlw\tt0,\t{}(sp)", offset)),
          None => binary.lhs().generate(ctx)?,
        }

        ctx.reg = 1;

        match ctx.stack.get(&binary.rhs()) {
          Some(offset) => ctx.code.push(format!("\tlw\tt1,\t{}(sp)", offset)),
          None => binary.rhs().generate(ctx)?,
        }

        ctx.reg = 0;

        let reg_result = "t0";
        let reg_lhs = "t0";
        let reg_rhs = "t1";
        match binary.op() {
          ir::BinaryOp::NotEq => {
            ctx.code.push(format!(
              "\t{}\t{}, {}, {}",
              "xor", reg_result, reg_lhs, reg_rhs
            ));
            ctx
              .code
              .push(format!("\t{}\t{}, {}", "snez", reg_result, reg_result));
          }
          ir::BinaryOp::Eq => {
            ctx.code.push(format!(
              "\t{}\t{}, {}, {}",
              "xor", reg_result, reg_lhs, reg_rhs
            ));
            ctx
              .code
              .push(format!("\t{}\t{}, {}", "seqz", reg_result, reg_result));
          }
          ir::BinaryOp::Gt => {
            ctx.code.push(format!(
              "\t{}\t{}, {}, {}",
              "slt", reg_result, reg_rhs, reg_lhs
            ));
          }
          ir::BinaryOp::Lt => {
            ctx.code.push(format!(
              "\t{}\t{}, {}, {}",
              "slt", reg_result, reg_lhs, reg_rhs
            ));
          }
          ir::BinaryOp::Ge => {
            ctx.code.push(format!(
              "\t{}\t{}, {}, {}",
              "slt", reg_result, reg_lhs, reg_rhs
            ));
            ctx.code.push(format!(
              "\t{}\t{}, {}, {}",
              "xori", reg_result, reg_result, "1"
            ));
          }
          ir::BinaryOp::Le => {
            ctx.code.push(format!(
              "\t{}\t{}, {}, {}",
              "slt", reg_result, reg_rhs, reg_lhs
            ));
            ctx.code.push(format!(
              "\t{}\t{}, {}, {}",
              "xori", reg_result, reg_result, "1"
            ));
          }
          ir::BinaryOp::Add => {
            ctx.code.push(format!(
              "\t{}\t{}, {}, {}",
              "add", reg_result, reg_lhs, reg_rhs
            ));
          }
          ir::BinaryOp::Sub => {
            ctx.code.push(format!(
              "\t{}\t{}, {}, {}",
              "sub", reg_result, reg_lhs, reg_rhs
            ));
          }
          ir::BinaryOp::Mul => {
            ctx.code.push(format!(
              "\t{}\t{}, {}, {}",
              "mul", reg_result, reg_lhs, reg_rhs
            ));
          }
          ir::BinaryOp::Div => {
            ctx.code.push(format!(
              "\t{}\t{}, {}, {}",
              "div", reg_result, reg_lhs, reg_rhs
            ));
          }
          ir::BinaryOp::Mod => {
            ctx.code.push(format!(
              "\t{}\t{}, {}, {}",
              "rem", reg_result, reg_lhs, reg_rhs
            ));
          }
          ir::BinaryOp::And => {
            ctx.code.push(format!(
              "\t{}\t{}, {}, {}",
              "and", reg_result, reg_lhs, reg_rhs
            ));
          }
          ir::BinaryOp::Or => {
            ctx.code.push(format!(
              "\t{}\t{}, {}, {}",
              "or", reg_result, reg_lhs, reg_rhs
            ));
          }
          ir::BinaryOp::Xor => {
            ctx.code.push(format!(
              "\t{}\t{}, {}, {}",
              "xor", reg_result, reg_lhs, reg_rhs
            ));
          }
          ir::BinaryOp::Shl => {
            ctx.code.push(format!(
              "\t{}\t{}, {}, {}",
              "sll", reg_result, reg_lhs, reg_rhs
            ));
          }
          ir::BinaryOp::Shr => {
            ctx.code.push(format!(
              "\t{}\t{}, {}, {}",
              "srl", reg_result, reg_lhs, reg_rhs
            ));
          }
          ir::BinaryOp::Sar => {
            ctx.code.push(format!(
              "\t{}\t{}, {}, {}",
              "sra", reg_result, reg_lhs, reg_rhs
            ));
          }
        }

        ctx.code.push(format!(
          "\tsw\tt0,\t{}(sp)",
          ctx
            .stack
            .get(self)
            .ok_or(Error::Other("Unallocated".to_string()))?
        ));
      }
      // ValueKind::Branch(branch) => todo!(),
      // ValueKind::Jump(jump) => todo!(),
      // ValueKind::Call(call) => todo!(),
      ValueKind::Return(ret) => {
        if let Some(val) = ret.value() {
          ctx.is_return_val = true;
          match ctx.stack.get(&val) {
            Some(offset) => ctx.code.push(format!("\tlw\ta0,\t{}(sp)", offset)),
            None => val.generate(ctx)?,
          }
          ctx.is_return_val = false
        }
      }
      _ => unreachable!(),
    }

    Ok(())
  }
}
