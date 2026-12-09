#![allow(dead_code)]

use std::collections::HashMap;

use koopa::front::Driver;
use koopa::ir::{self, BinaryOp, Type, TypeKind, ValueKind};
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

/// Lightweight Koopa IR interpreter covering Lv1-Lv9 instructions (scalars, control flow,
/// functions/recursion, global variables, arrays, and pointers). Panics on division/modulo by
/// zero, uninitialized memory loads, missing terminators, or exceeding `MAX_STEPS`.
pub fn eval_koopa(program: &ir::Program) -> i32 {
  Type::set_ptr_size(4);

  let mut mem: Vec<Option<i32>> = Vec::new();
  let mut globals: HashMap<ir::Value, i32> = HashMap::new();
  for &g in program.inst_layout() {
    let init = match program.borrow_value(g).kind() {
      ValueKind::GlobalAlloc(alloc) => alloc.init(),
      other => panic!("unexpected global instruction: {other:?}"),
    };
    let base = (mem.len() * 4) as i32;
    init_global_mem(program, init, &mut mem);
    globals.insert(g, base);
  }

  let main_func = program
    .func_layout()
    .iter()
    .copied()
    .find(|&f| program.func(f).name() == "@main")
    .expect("program has no @main function");

  let mut steps = 0usize;
  exec_func(program, main_func, &[], &globals, &mut mem, &mut steps).unwrap_or(0)
}

fn init_global_mem(program: &ir::Program, init: ir::Value, mem: &mut Vec<Option<i32>>) {
  let data = program.borrow_value(init);
  match data.kind() {
    ValueKind::Integer(int) => mem.push(Some(int.value())),
    ValueKind::ZeroInit(_) => {
      let words = data.ty().size() / 4;
      mem.extend(std::iter::repeat(Some(0)).take(words));
    }
    ValueKind::Aggregate(agg) => {
      let elems = agg.elems().to_vec();
      drop(data);
      for elem in elems {
        init_global_mem(program, elem, mem);
      }
    }
    other => panic!("unsupported global initializer in test interpreter: {other:?}"),
  }
}

fn exec_func(
  program: &ir::Program,
  func: ir::Function,
  args: &[i32],
  globals: &HashMap<ir::Value, i32>,
  mem: &mut Vec<Option<i32>>,
  steps: &mut usize,
) -> Option<i32> {
  let func_data = program.func(func);
  let dfg = func_data.dfg();

  let mut cur_bb = func_data
    .layout()
    .entry_bb()
    .unwrap_or_else(|| panic!("called declared-only function {}", func_data.name()));
  let mut values: HashMap<ir::Value, i32> = HashMap::new();

  let val_type = |val: ir::Value| -> Type {
    if val.is_global() {
      program.borrow_value(val).ty().clone()
    } else {
      dfg.value(val).ty().clone()
    }
  };

  let resolve = |values: &HashMap<ir::Value, i32>, val: ir::Value| -> i32 {
    if val.is_global() {
      return *globals.get(&val).expect("reference to unknown global");
    }
    match dfg.value(val).kind() {
      ValueKind::Integer(int) => int.value(),
      ValueKind::FuncArgRef(arg) => args[arg.index()],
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
      *steps += 1;
      assert!(
        *steps <= MAX_STEPS,
        "Koopa interpreter exceeded {MAX_STEPS} steps (possible infinite loop)"
      );

      let inst_data = dfg.value(inst);
      match inst_data.kind() {
        ValueKind::Alloc(_) => {
          values.entry(inst).or_insert_with(|| {
            let words = match inst_data.ty().kind() {
              TypeKind::Pointer(inner) => inner.size() / 4,
              other => panic!("alloc must have pointer type, got {other}"),
            };
            let base = (mem.len() * 4) as i32;
            mem.extend(std::iter::repeat(None).take(words));
            base
          });
        }
        ValueKind::Load(load) => {
          let addr = resolve(&values, load.src()) as usize;
          assert!(addr % 4 == 0, "unaligned load address {addr}");
          let val = mem[addr / 4].expect("load from uninitialized memory");
          values.insert(inst, val);
        }
        ValueKind::Store(store) => {
          let val = resolve(&values, store.value());
          let addr = resolve(&values, store.dest()) as usize;
          assert!(addr % 4 == 0, "unaligned store address {addr}");
          mem[addr / 4] = Some(val);
        }
        ValueKind::GetPtr(gp) => {
          let base = resolve(&values, gp.src());
          let idx = resolve(&values, gp.index());
          let stride = match val_type(gp.src()).kind() {
            TypeKind::Pointer(elem) => elem.size() as i32,
            other => panic!("getptr src must be pointer, got {other}"),
          };
          values.insert(inst, base + idx * stride);
        }
        ValueKind::GetElemPtr(gep) => {
          let base = resolve(&values, gep.src());
          let idx = resolve(&values, gep.index());
          let stride = match val_type(gep.src()).kind() {
            TypeKind::Pointer(inner) => match inner.kind() {
              TypeKind::Array(elem, _) => elem.size() as i32,
              other => panic!("getelemptr src must point to array, got {other}"),
            },
            other => panic!("getelemptr src must be pointer, got {other}"),
          };
          values.insert(inst, base + idx * stride);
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
        ValueKind::Call(call) => {
          let call_args: Vec<i32> = call.args().iter().map(|&a| resolve(&values, a)).collect();
          let ret = exec_func(program, call.callee(), &call_args, globals, mem, steps);
          if !inst_data.ty().is_unit() {
            values.insert(inst, ret.expect("non-void function returned without value"));
          }
        }
        ValueKind::Return(ret) => {
          return ret.value().map(|v| resolve(&values, v));
        }
        other => panic!("unsupported Koopa instruction in test interpreter: {other:?}"),
      }
    }

    cur_bb = next_bb.expect("basic block ended without a terminator instruction");
  }
}
