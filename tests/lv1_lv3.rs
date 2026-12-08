mod common;

use common::eval_sysy;

#[test]
fn lv1_literals_and_comments() {
  assert_eq!(eval_sysy("int main() { return 0; }"), 0);
  assert_eq!(eval_sysy("int main() { return 42; }"), 42);
  assert_eq!(eval_sysy("int main() { return 077; }"), 63);
  assert_eq!(eval_sysy("int main() { return 0x1a + 0X0F; }"), 41);
  assert_eq!(
    eval_sysy(
      r#"
      // single line comment
      int /* inline * comment ** / */ main() {
        /* multi-line
           comment */
        return 123; // trailing
      }
      "#
    ),
    123
  );
}

#[test]
fn lv3_unary_operators() {
  assert_eq!(eval_sysy("int main() { return +5; }"), 5);
  assert_eq!(eval_sysy("int main() { return -5; }"), -5);
  assert_eq!(eval_sysy("int main() { return -0; }"), 0);
  assert_eq!(eval_sysy("int main() { return !0; }"), 1);
  assert_eq!(eval_sysy("int main() { return !42; }"), 0);
  assert_eq!(eval_sysy("int main() { return !!42; }"), 1);
  assert_eq!(eval_sysy("int main() { return -+-!0; }"), 1);
}

#[test]
fn lv3_arithmetic_and_precedence() {
  assert_eq!(eval_sysy("int main() { return 1 + 2 * 3 - 4 / 2; }"), 5);
  assert_eq!(eval_sysy("int main() { return (1 + 2) * (3 - 4) / 2; }"), -1);
  assert_eq!(eval_sysy("int main() { return -7 / 2; }"), -3);
  assert_eq!(eval_sysy("int main() { return -7 % 2; }"), -1);
  assert_eq!(eval_sysy("int main() { return 7 % -2; }"), 1);
  assert_eq!(
    eval_sysy("int main() { return -2147483647 - 1; }"),
    i32::MIN
  );
}

#[test]
fn lv3_comparisons_and_equality() {
  assert_eq!(eval_sysy("int main() { return (1 < 2) + (2 < 2) * 10; }"), 1);
  assert_eq!(eval_sysy("int main() { return (2 <= 2) + (3 <= 2) * 10; }"), 1);
  assert_eq!(eval_sysy("int main() { return (3 > 2) + (2 > 2) * 10; }"), 1);
  assert_eq!(eval_sysy("int main() { return (2 >= 2) + (1 >= 2) * 10; }"), 1);
  assert_eq!(eval_sysy("int main() { return (5 == 5) + (5 != 5) * 10; }"), 1);
  assert_eq!(eval_sysy("int main() { return (5 != 6) + (5 == 6) * 10; }"), 1);
  // Chained relational: (3 > 2) == 1, then (1 > 0) == 1
  assert_eq!(eval_sysy("int main() { return 3 > 2 > 0; }"), 1);
}
