mod common;

use std::collections::HashSet;

use common::{compile_and_verify_riscv, koopa_text_to_riscv};

#[test]
fn codegen_minimal_return_skips_zero_stack_adjust() {
  let asm = koopa_text_to_riscv(
    r#"
    fun @main(): i32 {
    %entry:
      ret 42
    }
    "#,
  );

  assert!(asm.contains("\t.globl main\nmain:\n"));
  assert!(asm.contains("\tli\ta0, 42\n"));
  assert!(asm.contains("\tret\n"));
  assert!(
    !asm.contains("addi\tsp, sp, 0"),
    "should not emit no-op stack adjustment:\n{asm}"
  );
}

#[test]
fn codegen_multiple_returns_each_emit_epilogue() {
  let asm = koopa_text_to_riscv(
    r#"
    fun @main(): i32 {
    %entry:
      @x = alloc i32
      store 1, @x
      %0 = load @x
      br %0, %then, %else

    %then:
      ret 10

    %else:
      ret 20
    }
    "#,
  );

  let ret_count = asm.lines().filter(|l| l.trim() == "ret").count();
  let epilogue_restore_count = asm
    .lines()
    .filter(|l| l.trim().starts_with("addi\tsp, sp, ") && !l.contains('-'))
    .count();

  assert_eq!(ret_count, 2, "expected 2 ret instructions:\n{asm}");
  assert_eq!(
    epilogue_restore_count, 2,
    "each ret must restore sp before returning:\n{asm}"
  );
}

#[test]
fn codegen_branch_and_jump_targets_are_unique_and_defined() {
  let asm = compile_and_verify_riscv(
    r#"
    int main() {
      int a = 1, b = 2;
      if (a && b) {
        if (a || b) {
          a = 3;
        }
      } else {
        b = 4;
      }
      return a + b;
    }
    "#,
  );

  let mut defined_labels = HashSet::new();
  let mut referenced_labels = Vec::new();

  for line in asm.lines() {
    let trimmed = line.trim();
    if let Some(label) = trimmed.strip_suffix(':') {
      assert!(
        defined_labels.insert(label.to_string()),
        "duplicate assembly label `{label}`:\n{asm}"
      );
    } else if let Some(rest) = trimmed.strip_prefix("j\t") {
      referenced_labels.push(rest.trim().to_string());
    } else if let Some(rest) = trimmed
      .strip_prefix("bnez\t")
      .or_else(|| trimmed.strip_prefix("beqz\t"))
    {
      let target = rest.split(',').nth(1).expect("branch missing target").trim();
      referenced_labels.push(target.to_string());
    }
  }

  assert!(
    !referenced_labels.is_empty(),
    "expected branch/jump instructions in:\n{asm}"
  );
  for target in referenced_labels {
    assert!(
      defined_labels.contains(&target),
      "branch/jump target `{target}` not defined in:\n{asm}"
    );
  }
}

#[test]
fn codegen_large_stack_frame_stays_within_imm12_range() {
  // 600 local ints -> >= 2400 bytes of stack slots, exceeding 12-bit signed [-2048, 2047].
  let mut src = String::from("int main() {\n");
  for i in 0..600 {
    src.push_str(&format!("  int v{i} = {i};\n"));
  }
  src.push_str("  return v599;\n}\n");

  let asm = compile_and_verify_riscv(&src);

  // Verify every `addi sp, sp, IMM` and `lw/sw REG, IMM(sp)` immediate fits signed 12-bit.
  for line in asm.lines() {
    let trimmed = line.trim();
    if let Some(rest) = trimmed.strip_prefix("addi\t") {
      let imm: i32 = rest
        .split(',')
        .nth(2)
        .unwrap()
        .trim()
        .parse()
        .expect("addi immediate must parse as i32");
      assert!(
        (-2048..=2047).contains(&imm),
        "out-of-range addi immediate in `{trimmed}`"
      );
    } else if trimmed.starts_with("lw\t") || trimmed.starts_with("sw\t") {
      let mem = trimmed.split(',').nth(1).unwrap().trim();
      let off_str = mem.split('(').next().unwrap();
      let off: i32 = off_str.parse().expect("mem offset must parse as i32");
      assert!(
        (-2048..=2047).contains(&off),
        "out-of-range memory offset in `{trimmed}`"
      );
    }
  }
}

#[test]
fn codegen_lv8_calling_convention_ra_and_stack_args() {
  let asm = compile_and_verify_riscv(
    r#"
    int leaf(int a0, int a1, int a2, int a3, int a4, int a5, int a6, int a7, int a8, int a9) {
      return a8 + a9;
    }
    int main() {
      return leaf(1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
    }
    "#,
  );

  // `main` is non-leaf -> must save and restore `ra` around `call leaf`.
  assert!(asm.contains("\tcall\tleaf\n"), "missing call leaf:\n{asm}");
  assert!(asm.contains("\tsw\tra, "), "missing ra save in main:\n{asm}");
  assert!(asm.contains("\tlw\tra, "), "missing ra restore in main:\n{asm}");
  // 9th and 10th args go to 0(sp) and 4(sp) in caller.
  assert!(asm.contains("\tsw\tt0, 0(sp)\n"), "missing 9th arg spill:\n{asm}");
  assert!(asm.contains("\tsw\tt0, 4(sp)\n"), "missing 10th arg spill:\n{asm}");
}

#[test]
fn codegen_lv8_globals_emit_data_section_and_la() {
  let asm = compile_and_verify_riscv(
    r#"
    int g_zero;
    int g_val = 42;
    int main() {
      g_zero = g_val + 1;
      return g_zero;
    }
    "#,
  );

  assert!(asm.contains("\t.data\n"), "missing .data section:\n{asm}");
  assert!(asm.contains("g_zero:\n\t.zero 4\n"), "missing zeroinit global:\n{asm}");
  assert!(asm.contains("g_val:\n\t.word 42\n"), "missing word global:\n{asm}");
  assert!(asm.contains("\tla\tt1, g_val\n"), "missing la g_val:\n{asm}");
  assert!(asm.contains("\tla\tt1, g_zero\n"), "missing la g_zero:\n{asm}");
}

#[test]
fn codegen_lv9_global_aggregate_and_array_param_strides() {
  let asm = compile_and_verify_riscv(
    r#"
    int g[2][3] = {{1, 2}, {}};

    int read_2d(int m[][3], int i, int j) {
      return m[i][j];
    }

    int main() {
      return read_2d(g, 0, 1);
    }
    "#,
  );

  // Global aggregate emits `.word 1`, `.word 2`, `.word 0`, `.zero 12`.
  assert!(
    asm.contains("g:\n\t.word 1\n\t.word 2\n\t.word 0\n\t.zero 12\n"),
    "unexpected global aggregate layout:\n{asm}"
  );
  // `getptr` on `*[i32, 3]` uses stride 12; `getelemptr` on `[i32, 3]` uses stride 4.
  assert!(asm.contains("\tli\tt2, 12\n"), "missing row stride 12:\n{asm}");
  assert!(asm.contains("\tli\tt2, 4\n"), "missing elem stride 4:\n{asm}");
}
