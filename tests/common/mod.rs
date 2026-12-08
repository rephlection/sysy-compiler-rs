#![allow(dead_code)]

use std::collections::HashMap;

use koopa::front::Driver;
use koopa::ir::{self, BinaryOp, ValueKind};
use sysy_compiler_rs::{Error, backend_riscv, frontend_koopa, koopa_to_text};

const MAX_STEPS: usize = 100_000;

/// Compiles SysY source to Koopa IR, serializes to text, and parses it back
/// through `koopa::front::Driver` to verify lexical/syntactic/structural validity.
pub fn compile_and_verify_koopa(src: &str) -> ir::Program {
  let program = frontend_koopa(src).unwrap_or_else(|e| panic!("frontend failed: {e}\nsrc:\n{src}"));
  let text = koopa_to_text(&program).expect("Koopa text serialization failed");
  Driver::from(text.as_str())
    .generate_program()
    .unwrap_or_else(|e| panic!("Koopa round-trip parse failed: {e:?}\nIR:\n{text}"))
}

/// Compiles SysY source to Koopa IR (with round-trip verification) and executes `@main`
/// in the lightweight in-memory Koopa interpreter, returning its `i32` exit value.
pub fn eval_sysy(src: &str) -> i32 {
  let program = compile_and_verify_koopa(src);
  eval_koopa(&program)
}

/// Asserts that compiling `src` through the frontend returns an `Err` and returns it.
pub fn compile_err(src: &str) -> Error {
  match frontend_koopa(src) {
    Ok(_) => panic!("expected frontend error, but succeeded:\n{src}"),
    Err(err) => err,
  }
}

/// Compiles SysY source through Koopa round-trip verification and lowers to RV32IM assembly.
pub fn compile_and_verify_riscv(src: &str) -> String {
  let program = compile_and_verify_koopa(src);
  backend_riscv(&program)
}

/// Parses hand-written Koopa IR text and lowers it directly to RV32IM assembly.
pub fn koopa_text_to_riscv(ir_text: &str) -> String {
  let program = Driver::from(ir_text)
    .generate_program()
    .unwrap_or_else(|e| panic!("invalid test Koopa IR: {e:?}\n{ir_text}"));
  backend_riscv(&program)
}

/// Lightweight Koopa IR interpreter covering Lv1-Lv7 instructions.
/// Panics on division/modulo by zero, uninitialized local loads, missing terminators,
/// or exceeding `MAX_STEPS`.
pub fn eval_koopa(program: &ir::Program) -> i32 {
  let main_func = program
    .func_layout()
    .iter()
    .copied()
    .find(|&f| program.func(f).name() == "@main")
    .expect("program has no @main function");
  let func_data = program.func(main_func);
  let dfg = func_data.dfg();

  let mut cur_bb = func_data
    .layout()
    .entry_bb()
    .expect("@main has no entry basic block");
  let mut values: HashMap<ir::Value, i32> = HashMap::new();
  let mut memory: HashMap<ir::Value, Option<i32>> = HashMap::new();
  let mut steps = 0usize;

  let resolve = |values: &HashMap<ir::Value, i32>, val: ir::Value| -> i32 {
    match dfg.value(val).kind() {
      ValueKind::Integer(int) => int.value(),
      _ => *values
        .get(&val)
        .unwrap_or_else(|| panic!("operand {val:?} has not been evaluated")),
    }
  };

  loop {
    let bb_node = func_data
      .layout()
      .bbs()
      .node(&cur_bb)
      .expect("jumped to basic block not present in layout");

    let mut next_bb: Option<ir::BasicBlock> = None;

    for (&inst, _) in bb_node.insts() {
      steps += 1;
      assert!(
        steps <= MAX_STEPS,
        "Koopa interpreter exceeded {MAX_STEPS} steps (possible infinite loop)"
      );

      match dfg.value(inst).kind() {
        ValueKind::Alloc(_) => {
          memory.entry(inst).or_insert(None);
        }
        ValueKind::Load(load) => {
          let val = memory
            .get(&load.src())
            .expect("load from unallocated slot")
            .expect("load from uninitialized local variable");
          values.insert(inst, val);
        }
        ValueKind::Store(store) => {
          let val = resolve(&values, store.value());
          let slot = memory
            .get_mut(&store.dest())
            .expect("store to unallocated slot");
          *slot = Some(val);
        }
        ValueKind::Binary(bin) => {
          let lhs = resolve(&values, bin.lhs());
          let rhs = resolve(&values, bin.rhs());
          let res = match bin.op() {
            BinaryOp::NotEq => i32::from(lhs != rhs),
            BinaryOp::Eq => i32::from(lhs == rhs),
            BinaryOp::Gt => i32::from(lhs > rhs),
            BinaryOp::Lt => i32::from(lhs < rhs),
            BinaryOp::Ge => i32::from(lhs >= rhs),
            BinaryOp::Le => i32::from(lhs <= rhs),
            BinaryOp::Add => lhs.wrapping_add(rhs),
            BinaryOp::Sub => lhs.wrapping_sub(rhs),
            BinaryOp::Mul => lhs.wrapping_mul(rhs),
            BinaryOp::Div => {
              assert!(rhs != 0, "runtime division by zero");
              lhs.wrapping_div(rhs)
            }
            BinaryOp::Mod => {
              assert!(rhs != 0, "runtime modulo by zero");
              lhs.wrapping_rem(rhs)
            }
            BinaryOp::And => lhs & rhs,
            BinaryOp::Or => lhs | rhs,
            BinaryOp::Xor => lhs ^ rhs,
            BinaryOp::Shl => lhs.wrapping_shl(rhs as u32),
            BinaryOp::Shr => ((lhs as u32).wrapping_shr(rhs as u32)) as i32,
            BinaryOp::Sar => lhs.wrapping_shr(rhs as u32),
          };
          values.insert(inst, res);
        }
        ValueKind::Branch(br) => {
          let cond = resolve(&values, br.cond());
          next_bb = Some(if cond != 0 {
            br.true_bb()
          } else {
            br.false_bb()
          });
          break;
        }
        ValueKind::Jump(jmp) => {
          next_bb = Some(jmp.target());
          break;
        }
        ValueKind::Return(ret) => {
          return ret.value().map_or(0, |v| resolve(&values, v));
        }
        other => panic!("unsupported Koopa instruction in test interpreter: {other:?}"),
      }
    }

    cur_bb = next_bb.expect("basic block ended without a terminator instruction");
  }
}
