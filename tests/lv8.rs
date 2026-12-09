mod common;

use common::{compile_and_verify_koopa, compile_err, eval_sysy};
use sysy_compiler_rs::Error;

#[test]
fn lv8_functions_void_and_recursion() {
  assert_eq!(
    eval_sysy(
      r#"
      void nop() {
        return;
      }
      void implicit_void_ret(int x) {
        if (x > 0) return;
      }
      int fib(int n) {
        if (n <= 1) return n;
        return fib(n - 1) + fib(n - 2);
      }
      int main() {
        nop();
        implicit_void_ret(0);
        return fib(10);
      }
      "#
    ),
    55
  );
}

#[test]
fn lv8_params_mutable_and_more_than_eight() {
  assert_eq!(
    eval_sysy(
      r#"
      int sum10(int a0, int a1, int a2, int a3, int a4, int a5, int a6, int a7, int a8, int a9) {
        a0 = a0 * 2;
        a9 = a9 * 3;
        return a0 + a1 + a2 + a3 + a4 + a5 + a6 + a7 + a8 + a9;
      }
      int main() {
        return sum10(1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
      }
      "#
    ),
    2 + 2 + 3 + 4 + 5 + 6 + 7 + 8 + 9 + 30
  );
}

#[test]
fn lv8_globals_shadowing_and_side_effects_in_short_circuit() {
  assert_eq!(
    eval_sysy(
      r#"
      const int BASE = 10;
      int counter;
      int value = BASE + 5;

      int bump() {
        counter = counter + 1;
        return counter;
      }

      int main() {
        // Short-circuit must prevent `bump()` from running on the skipped branch.
        int a = 0 && bump();
        int b = 1 || bump();
        int c = 1 && bump();
        int d = 0 || bump();
        // Local variable shadows global `value` without mutating it.
        int value = 100;
        return counter * 1000 + value + a + b + c + d;
      }
      "#
    ),
    2 * 1000 + 100 + 0 + 1 + 1 + 1
  );
}

#[test]
fn lv8_lib_function_declarations_round_trip() {
  // Verify SysY runtime library functions are pre-declared and pass Koopa round-trip validation.
  let _program = compile_and_verify_koopa(
    r#"
    int main() {
      starttime();
      int x = getint();
      int c = getch();
      putint(x + c);
      putch(10);
      stoptime();
      return 0;
    }
    "#,
  );
}

#[test]
fn lv8_negative_errors() {
  // Parameter redefinition in function body's outer block must error (same scope).
  assert!(matches!(
    compile_err("int f(int x) { int x = 1; return x; } int main() { return f(0); }"),
    Error::DuplicateSymbol(ref s) if s == "x"
  ));

  // Void variable / const / param must be rejected semantically.
  assert!(matches!(
    compile_err("void x; int main() { return 0; }"),
    Error::InvalidVoidType(_)
  ));
  assert!(matches!(
    compile_err("int f(void x) { return 0; } int main() { return 0; }"),
    Error::InvalidVoidType(_)
  ));
  assert!(matches!(
    compile_err("int main() { const void c = 1; return 0; }"),
    Error::InvalidVoidType(_)
  ));

  // Non-constant global initializer or function call in const must error.
  assert!(matches!(
    compile_err("int a = 1; int b = a; int main() { return b; }"),
    Error::NonConstExpr
  ));
  assert!(matches!(
    compile_err("int f() { return 1; } int main() { const int c = f(); return c; }"),
    Error::NonConstExpr
  ));
}
