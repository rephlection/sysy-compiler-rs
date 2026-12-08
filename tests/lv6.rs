mod common;

use common::eval_sysy;

#[test]
fn lv6_if_else_and_else_if_chain() {
  let src = |x: i32| {
    format!(
      r#"
      int main() {{
        int x = {x};
        int r = 0;
        if (x < 0) {{
          r = -1;
        }} else if (x == 0) {{
          r = 0;
        }} else {{
          r = 1;
        }}
        return r;
      }}
      "#
    )
  };
  assert_eq!(eval_sysy(&src(-5)), -1);
  assert_eq!(eval_sysy(&src(0)), 0);
  assert_eq!(eval_sysy(&src(9)), 1);
}

#[test]
fn lv6_dangling_else_binds_to_inner_if() {
  // `else` must bind to `if (b)`, NOT `if (a)`.
  let src = |a: i32, b: i32| {
    format!(
      r#"
      int main() {{
        int a = {a}, b = {b}, r = 10;
        if (a)
          if (b)
            r = 1;
          else
            r = 2;
        return r;
      }}
      "#
    )
  };
  assert_eq!(eval_sysy(&src(1, 1)), 1);
  assert_eq!(eval_sysy(&src(1, 0)), 2);
  assert_eq!(eval_sysy(&src(0, 1)), 10);
  assert_eq!(eval_sysy(&src(0, 0)), 10);
}

#[test]
fn lv6_multiple_returns_and_unreachable_merge_bb() {
  // Both branches return -> `end_bb` is unreachable and must not produce a malformed empty block.
  assert_eq!(
    eval_sysy(
      r#"
      int main() {
        int a = 3;
        if (a > 2) {
          return 11;
        } else {
          return 22;
        }
        return 1 / 0;
      }
      "#
    ),
    11
  );

  // Nested if where all paths return at end of function.
  assert_eq!(
    eval_sysy(
      r#"
      int main() {
        int a = 1, b = 0;
        if (a) {
          if (b) return 1;
          else return 2;
        } else {
          return 3;
        }
      }
      "#
    ),
    2
  );

  // Single-branch early return with fallthrough to merge block.
  assert_eq!(
    eval_sysy(
      r#"
      int main() {
        int a = 0;
        if (a) {
          return 99;
        }
        return 42;
      }
      "#
    ),
    42
  );
}

#[test]
fn lv6_short_circuit_skips_div_and_mod_by_zero() {
  // Compile-time literal operands evaluated at runtime without crashing on RHS div0/mod0.
  assert_eq!(eval_sysy("int main() { return 1 || (1 / 0); }"), 1);
  assert_eq!(eval_sysy("int main() { return 0 && (1 / 0); }"), 0);
  assert_eq!(eval_sysy("int main() { return 1 || (1 % 0); }"), 1);
  assert_eq!(eval_sysy("int main() { return 0 && (1 % 0); }"), 0);

  // Runtime variable operands guarding division by zero.
  assert_eq!(
    eval_sysy(
      r#"
      int main() {
        int x = 0;
        int a = x && (10 / x);
        int b = (x == 0) || (10 % x);
        return a * 10 + b;
      }
      "#
    ),
    1
  );
}

#[test]
fn lv6_logical_normalization_and_nested_short_circuit() {
  // Logical results must always normalize to 0 or 1.
  assert_eq!(eval_sysy("int main() { int a = 5, b = 7; return a && b; }"), 1);
  assert_eq!(eval_sysy("int main() { int a = 0, b = -9; return a || b; }"), 1);
  assert_eq!(eval_sysy("int main() { int a = -3, b = 0; return a && b; }"), 0);

  // Nested left- and right-associative short-circuit expressions inside `if`.
  assert_eq!(
    eval_sysy(
      r#"
      int main() {
        int a = 0, b = 2, c = 0;
        if ((a || b) && (c || (b > 1) || (1 / 0))) {
          if (a && (b || (1 / 0))) {
            return 100;
          }
          return 77;
        }
        return 0;
      }
      "#
    ),
    77
  );
}
