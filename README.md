# sysy-compiler-rs

A SysY compiler written in Rust (edition 2024) for the PKU Compiler Practice course ([online docs](https://pku-minic.github.io/online-doc/#/)).

## Compilation Pipeline

```text
SysY source
  -> src/frontend/{lexer.rs,tokens.rs}  (Logos lexer)
  -> src/frontend/{parser.lalrpop,ast.rs} (LALRPOP parser -> AST)
  -> src/frontend/irgen{,.rs,/context.rs} (AST -> Koopa IR)
  -> src/backend/codegen{,.rs,/context.rs,/reg.rs} (Koopa IR -> RV32IM assembly)
```

Library entrypoints are exposed in `src/lib.rs` (`frontend_parse`, `frontend_irgen`, `frontend_koopa`, `frontend_koopa_text`, `koopa_to_text`, `backend_riscv`, `compile_riscv`), while `src/main.rs` provides the thin CLI wrapper.

## Usage

```sh
cargo run --locked -- -koopa <input.c> -o <output.koopa>
cargo run --locked -- -riscv <input.c> -o <output.S>
cargo run --locked -- -debug <input.c> -o /dev/null
```

## Current Progress

- **Lv1 – Lv5**: verified (Koopa & RISC-V `autotest` passing)
- **Lv6 (`if-else`, `&&` / `||` short-circuiting)**: verified (Koopa 8/8, RISC-V 8/8)
- **Lv7 (`while`, `break`, `continue`)**: verified (Koopa 12/12, RISC-V 12/12)
- **Lv8 (functions, SysY runtime lib decls, global variables)**: verified (Koopa 12/12, RISC-V 12/12)
- **Lv9 (1D/multi-dim arrays & array parameters)**: verified (Koopa 22/22, RISC-V 22/22)

---

## Test Plan

Testing is organized into **two complementary tiers**: a fast native Cargo test suite for rapid iteration and negative/structural testing, plus the official course `autotest` container for full RISC-V execution verification.

### Tier 1: Native Cargo Integration Tests (`cargo test`)

Runs locally in milliseconds with **zero extra crate dependencies** and no Docker/QEMU overhead.

#### Architecture (`tests/common/mod.rs`)

Every frontend semantic test passes through three automatic checks:
1. **Frontend compilation** (`frontend_koopa`)
2. **Koopa IR round-trip validation**: serializes to text via `koopa_to_text` and parses back via `koopa::front::Driver` to immediately catch illegal symbol names, missing terminators, or malformed IR.
3. **In-memory Koopa IR execution** (`eval_koopa`): executes `@main` directly on the round-tripped `ir::Program` with a step budget (`100_000` steps to catch infinite loops), runtime `div 0` / `mod 0` panics (proving short-circuiting actually skips RHS), and uninitialized local-slot checks.

#### Test Suites

| File | Focus | Key Cases Covered |
| --- | --- | --- |
| `tests/lv1_lv3.rs` | Lexing, parsing, expressions | Dec/oct/hex literals, line & block comments, unary ops (`+`/`-`/`!`), arithmetic & precedence, signed truncation & `INT_MIN`, comparisons |
| `tests/lv4_lv5.rs` | Constants, vars, scopes, errors | `const` eval (incl. const short-circuit `1 \|\| (1 / 0)`), `var` init/assign, nested block shadowing, early `return` + dead code, negative errors (`UndefinedSymbol`, `DuplicateSymbol`, `AssignToConst`, `NonConstExpr`, `DivByZero`, `Parse`) |
| `tests/lv6.rs` | Control flow & short-circuiting | `if` / `if-else` / `else if`, dangling `else` binding, multi-return & unreachable merge blocks, runtime `&&`/`\|\|` guarding `div 0`/`mod 0`, `0`/`1` normalization, nested short-circuiting |
| `tests/lv7.rs` | Loops & jump targets | `while` loops, zero-iteration loops, `break` / `continue` with dead code, nested loops + short-circuit condition, `while` dangling `else`, `BreakOutsideLoop` / `ContinueOutsideLoop` errors |
| `tests/lv8.rs` | Functions, lib decls & globals | `void` / `int` functions, recursion (`fib`), mutable & >8 params, global vars/consts & shadowing, side-effect short-circuiting, SysY lib `decl` round-trip, `InvalidVoidType` / `NonConstExpr` / param-redef errors |
| `tests/lv9.rs` | Arrays & array parameters | 1D/multi-dim global & local `const`/`var` arrays, brace alignment & zero-padding, 1D/multi-dim array parameters (`getptr`/`getelemptr`), mutation & forwarding, runtime lib decay, `InvalidArrayDim` / `InvalidInitVal` / `AssignToConst` errors |
| `tests/codegen.rs` | Decoupled RV32IM backend checks | Zero-stack-frame omission of `addi sp, sp, 0`, per-return epilogue emission, unique & defined `.L_bb_*` branch/jump labels, large stack frames (`> 2048` bytes), `ra` save/restore & stack args (>8), `.data` + `la` global addressing, aggregate `.word`/`.zero` & array stride lowering |

#### Running Native Tests

```sh
# Run all suites
cargo test --locked

# Run a specific level or backend suite
cargo test --locked --test lv6
cargo test --locked --test codegen
```

#### Extending for Upcoming Levels

- All SysY course levels (Lv1–Lv9) are covered by Tier 1 and Tier 2 suites.

### Tier 2: End-to-End Course `autotest` (Docker)

Used for final level sign-off and full RISC-V binary execution under the course harness (`test.sh`):

```sh
docker run --rm --platform linux/amd64 \
  --mount "type=bind,src=$HOST_REPO,dst=/root/compiler,readonly" \
  -v sysy-autotest-wd:/root/wd \
  -v sysy-cargo-registry:/root/.cargo/registry \
  -e CARGO_BUILD_JOBS=2 \
  -e CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=clang \
  -e 'RUSTFLAGS=-C link-arg=-fuse-ld=lld -C link-arg=-Wl,--threads=1' \
  myimage:rust-updated bash -ec '
    cd /root
    bash compiler/test.sh koopa lv6
    bash compiler/test.sh riscv lv6
  '
```
