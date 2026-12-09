mod common;

use common::{compile_err, eval_sysy};
use sysy_compiler_rs::Error;

#[test]
fn lv7_while_basic_and_zero_iterations() {
  assert_eq!(
    eval_sysy(
      r#"
      int main() {
        int i = 1, sum = 0;
        while (i <= 10) {
          sum = sum + i;
          i = i + 1;
        }
        return sum;
      }
      "#
    ),
    55
  );

  // Condition initially false -> body never executes.
  assert_eq!(
    eval_sysy(
      r#"
      int main() {
        int x = 42;
        while (0) {
          x = 1 / 0;
        }
        return x;
      }
      "#
    ),
    42
  );
}

#[test]
fn lv7_break_and_continue_with_dead_code() {
  // Skip even numbers with `continue`, stop at 9 with `break`, ignore dead div0 after both.
  assert_eq!(
    eval_sysy(
      r#"
      int main() {
        int i = 0, sum = 0;
        while (1) {
          i = i + 1;
          if (i == 9) {
            break;
            int dead1 = 1 / 0;
          }
          if (i % 2 == 0) {
            continue;
            int dead2 = 1 / 0;
          }
          sum = sum + i;
        }
        return sum;
      }
      "#
    ),
    1 + 3 + 5 + 7
  );
}

#[test]
fn lv7_nested_while_and_short_circuit_condition() {
  // Inner break/continue must only target the inner loop; short-circuit guards div0 in cond.
  assert_eq!(
    eval_sysy(
      r#"
      int main() {
        int i = 0, total = 0;
        while (i < 4) {
          int j = 0;
          while (j < 5 && (j == 0 || (10 / j) > 2)) {
            j = j + 1;
            if (j == 2) continue;
            total = total + j;
          }
          i = i + 1;
          if (i == 3) break;
        }
        return total;
      }
      "#
    ),
    // For each of 3 outer iterations: j goes 0->1 (+1), 1->2 (continue), 2->3 (+3), 3->4 (+4), then 10/4==2 fails cond.
    3 * (1 + 3 + 4)
  );
}

#[test]
fn lv7_while_dangling_else_grammar() {
  // `if (a) while (b) if (c) ... else ...` binds `else` to inner `if (c)`.
  assert_eq!(
    eval_sysy(
      r#"
      int main() {
        int a = 1, b = 1, c = 0, r = 0;
        if (a)
          while (b)
            if (c)
              r = 1;
            else {
              r = 2;
              b = 0;
            }
        return r;
      }
      "#
    ),
    2
  );
}

#[test]
fn lv7_negative_break_continue_outside_loop() {
  assert!(matches!(
    compile_err("int main() { break; return 0; }"),
    Error::BreakOutsideLoop
  ));
  assert!(matches!(
    compile_err("int main() { continue; return 0; }"),
    Error::ContinueOutsideLoop
  ));
  assert!(matches!(
    compile_err("int main() { while (0) {} break; return 0; }"),
    Error::BreakOutsideLoop
  ));
}
