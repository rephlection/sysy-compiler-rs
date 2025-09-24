use crate::Result;
use koopa::ir;

trait RiscvGenerator {
  fn generate(&self, code: &mut Vec<String>) -> Result<()>;
}

pub fn generate_riscv(program: &ir::Program) -> Result<Vec<String>> {
  let mut code = vec![];
  program.generate(&mut code)?;
  Ok(code)
}

impl RiscvGenerator for ir::Program {
  fn generate(&self, code: &mut Vec<String>) -> Result<()> {
    code.push(format!("\t.text"));
    for &func in self.func_layout() {
      let func_data = self.func(func);
      let func_name: String = func_data.name().chars().skip(1).collect();
      code.push(format!("\t.global {}", func_name));
      func_data.generate(code)?;
    }
    Ok(())
  }
}

impl RiscvGenerator for ir::FunctionData {
  fn generate(&self, code: &mut Vec<String>) -> Result<()> {
    for (&bb, bb_node) in self.layout().bbs() {
      let bb_data = self.dfg().bb(bb);
      if let Some(name) = bb_data.name() {
        if name == "%entry" {
          let func_name: String = self.name().chars().skip(1).collect();
          code.push(format!("{}:", func_name));
        }
      }

      for (&inst, _) in bb_node.insts() {
        generate(inst, code, self);
      }
    }
    Ok(())
  }
}

fn generate(inst: ir::Value, code: &mut Vec<String>, func_data: &ir::FunctionData) {
  use koopa::ir::ValueKind;
  let inst_data = func_data.dfg().value(inst);
  match inst_data.kind() {
    ValueKind::Integer(int) => {
      code.push(format!("\tli a0, {}", int.value()));
    }
    ValueKind::Return(ret) => {
      if let Some(val) = ret.value() {
        generate(val, code, func_data);
        code.push(format!("\tret"));
      } else {
        code.push(format!("\tret"));
      }
    }
    _ => unreachable!(),
  }
}
