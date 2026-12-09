mod common;

use common::{compile_and_verify_koopa, compile_err, eval_sysy};
use sysy_compiler_rs::Error;

#[test]
fn lv9_1d_arrays_global_local_const_and_zero_padding() {
  let src = r#"
    const int gc[4] = {1, 2};
    int g0[3];
    int g1[4] = {10, 20, 30};

    int main() {
      const int lc[3] = {5};
      int lv[4] = {1, 2 + lc[0]};
      int uninit[2];
      uninit[0] = gc[0] + gc[1] + gc[2] + gc[3];
      uninit[1] = g0[0] + g0[2] + g1[1] + g1[3] + lv[0] + lv[1] + lv[3];
      return uninit[0] + uninit[1];
    }
  "#;
  // uninit[0] = 1 + 2 + 0 + 0 = 3
  // uninit[1] = 0 + 0 + 20 + 0 + 1 + 7 + 0 = 28
  assert_eq!(eval_sysy(src), 31);
}

#[test]
fn lv9_multidim_alignment_and_nested_braces() {
  let src = r#"
    int g[2][3][4] = {1, 2, 3, 4, {5}, {6}, {7, 8}};

    int main() {
      int a[2][3][4] = {1, 2, 3, 4, {5}, {6}, {7, 8}};
      int z[2][2] = {};
      int sum = 0;
      sum = sum + g[0][0][3]; // 4
      sum = sum + g[0][1][0]; // 5
      sum = sum + g[0][1][1]; // 0
      sum = sum + g[0][2][0]; // 6
      sum = sum + g[1][0][0]; // 7
      sum = sum + g[1][0][1]; // 8
      sum = sum + g[1][1][0]; // 0
      sum = sum + a[0][2][0] + a[1][0][1]; // 6 + 8
      sum = sum + z[0][0] + z[1][1]; // 0
      return sum;
    }
  "#;
  // 4 + 5 + 0 + 6 + 7 + 8 + 0 + 6 + 8 = 44
  assert_eq!(eval_sysy(src), 44);
}

#[test]
fn lv9_array_params_1d_and_multidim_mutation_and_forwarding() {
  let src = r#"
    const int COLS = 3;

    void inc_row(int row[], int len) {
      int i = 0;
      while (i < len) {
        row[i] = row[i] + 1;
        i = i + 1;
      }
    }

    int sum_2d(int mat[][COLS], int rows) {
      int r = 0;
      int acc = 0;
      while (r < rows) {
        inc_row(mat[r], COLS);
        int c = 0;
        while (c < COLS) {
          acc = acc + mat[r][c];
          c = c + 1;
        }
        r = r + 1;
      }
      return acc;
    }

    int forward_2d(int m[][3], int rows) {
      return sum_2d(m, rows);
    }

    int main() {
      int a[2][3] = {{1, 2, 3}, {4, 5, 6}};
      // Each of 6 elements is incremented by 1 -> (1+..+6) + 6 = 27
      int s1 = forward_2d(a, 2);
      // Verify mutation persisted in caller: a[1][2] was 6, now 7.
      return s1 + a[1][2];
    }
  "#;
  assert_eq!(eval_sysy(src), 34);
}

#[test]
fn lv9_array_lib_decay_round_trip() {
  // Verify array-to-pointer decay for SysY runtime `getarray` / `putarray` passes Koopa round-trip.
  let src = r#"
    int g[4] = {1, 2, 3, 4};
    int main() {
      int local[2][4] = {};
      int n = getarray(local[1]);
      putarray(n, g);
      return n;
    }
  "#;
  compile_and_verify_koopa(src);
}

#[test]
fn lv9_negative_errors() {
  assert!(matches!(
    compile_err("int main() { int a[0]; return 0; }"),
    Error::InvalidArrayDim(0)
  ));
  assert!(matches!(
    compile_err("int main() { int a[-2]; return 0; }"),
    Error::InvalidArrayDim(-2)
  ));
  assert!(matches!(
    compile_err("int main() { const int a[2] = {1, 2}; a[0] = 3; return 0; }"),
    Error::AssignToConst(name) if name == "a"
  ));
  assert!(matches!(
    compile_err("int main() { int a[2][3] = {1, {2}}; return 0; }"),
    Error::InvalidInitVal(_)
  ));
  assert!(matches!(
    compile_err("int main() { int a[2] = {1, 2, 3}; return 0; }"),
    Error::InvalidInitVal(_)
  ));
  assert!(matches!(
    compile_err("int main() { int a[2] = 1; return 0; }"),
    Error::InvalidInitVal(_)
  ));
}
