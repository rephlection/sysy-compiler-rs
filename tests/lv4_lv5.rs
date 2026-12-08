mod common;

use common::{compile_err, eval_sysy};
use sysy_compiler_rs::Error;

#[test]
fn lv4_const_eval_and_short_circuit() {
  assert_eq!(
    eval_sysy(
      r#"
      int main() {
        const int a = 3, b = a * 4 + 2;
        const int c = 1 || (1 / 0);
        const int d = 0 && (1 % 0);
        return b + c * 10 + d * 100;
      }
      "#
    ),
    24
  );
}

#[test]
fn lv4_vars_and_assignments() {
  assert_eq!(
    eval_sysy(
      r#"
      int main() {
        int a, b = 10;
        a = b + 5;
        b = a * 2;
        return a + b;
      }
      "#
    ),
    45
  );
}

#[test]
fn lv5_blocks_shadowing_and_early_return() {
  assert_eq!(
    eval_sysy(
      r#"
      int main() {
        int a = 1;
        {
          a = 2;
          int a = 3;
          {
            int a = 4;
            ;
            a + 1;
          }
          a = a + 10;
        }
        return a;
      }
      "#
    ),
    2
  );

  // Dead code after early return (including runtime div0) must not execute.
  assert_eq!(
    eval_sysy(
      r#"
      int main() {
        {
          int x = 7;
          return x;
          int y = 1 / 0;
        }
        return 1 / 0;
      }
      "#
    ),
    7
  );
}

#[test]
fn lv4_lv5_negative_errors() {
  assert!(matches!(
    compile_err("int main() { return x; }"),
    Error::UndefinedSymbol(ref s) if s == "x"
  ));

  assert!(matches!(
    compile_err("int main() { int x = 1; int x = 2; return x; }"),
    Error::DuplicateSymbol(ref s) if s == "x"
  ));

  assert!(matches!(
    compile_err("int main() { const int c = 1; c = 2; return c; }"),
    Error::AssignToConst(ref s) if s == "c"
  ));

  assert!(matches!(
    compile_err("int main() { int x = 1; const int c = x + 1; return c; }"),
    Error::NonConstExpr
  ));

  assert!(matches!(
    compile_err("int main() { const int c = 1 / 0; return c; }"),
    Error::DivByZero
  ));

  assert!(matches!(
    compile_err("int main() { const int c = 1 % 0; return c; }"),
    Error::DivByZero
  ));

  assert!(matches!(
    compile_err("int main( { return 0; }"),
    Error::Parse(_)
  ));
}
