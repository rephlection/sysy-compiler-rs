use super::ast;
use crate::{Error, Result};
use context::{Context, Symbol};
use koopa::ir::{
  self,
  types::{Type, TypeKind},
};

pub mod context;

pub fn generate_koopa(ast: &ast::CompUnit) -> Result<ir::Program> {
  let mut ctx = Context::new();
  ast.generate(&mut ctx)?;
  Ok(ctx.program)
}

trait KoopaGenerator {
  type T;

  fn generate(&self, ctx: &mut Context) -> Result<Self::T>;
}

trait ConstEval {
  fn eval(&self, ctx: &Context) -> Result<i32>;
}

impl ast::CompUnit {
  fn decl_lib_funs(&self, ctx: &mut Context) {
    let lib_funcs = [
      ("getint", vec![], Type::get_i32()),
      ("getch", vec![], Type::get_i32()),
      (
        "getarray",
        vec![Type::get_pointer(Type::get_i32())],
        Type::get_i32(),
      ),
      ("putint", vec![Type::get_i32()], Type::get_unit()),
      ("putch", vec![Type::get_i32()], Type::get_unit()),
      (
        "putarray",
        vec![Type::get_i32(), Type::get_pointer(Type::get_i32())],
        Type::get_unit(),
      ),
      ("starttime", vec![], Type::get_unit()),
      ("stoptime", vec![], Type::get_unit()),
    ];
    for (name, params, ret_ty) in lib_funcs {
      ctx.func_decl(name, params, ret_ty);
    }
  }
}

impl KoopaGenerator for ast::CompUnit {
  type T = ();

  fn generate(&self, ctx: &mut Context) -> Result<Self::T> {
    self.decl_lib_funs(ctx);
    for comp_unit_item in &self.comp_unit_items {
      match comp_unit_item {
        ast::CompUnitItem::FuncDef(func_def) => func_def.generate(ctx)?,
        ast::CompUnitItem::Decl(decl) => decl.generate(ctx)?,
      }
    }
    Ok(())
  }
}

impl KoopaGenerator for ast::FuncDef {
  type T = ();

  fn generate(&self, ctx: &mut Context) -> Result<Self::T> {
    let func_type = match self.func_type {
      ast::VType::Int => Type::get_i32(),
      ast::VType::Void => Type::get_unit(),
    };
    let params = self
      .func_f_params
      .iter()
      .map(|param| {
        if param.b_type == ast::VType::Void {
          return Err(Error::InvalidVoidType(param.ident.clone()));
        }
        let ty = match &param.dims {
          None => Type::get_i32(),
          Some(dims) => {
            let dims = eval_dims(dims, ctx)?;
            Type::get_pointer(build_array_type(&dims))
          }
        };
        Ok((Some(format!("@{}", param.ident)), ty))
      })
      .collect::<Result<Vec<_>>>()?;
    ctx.func_enter(&self.ident, params, func_type)?;

    let entry = ctx.dfg_bb_create(Some("%entry".into()));
    ctx.layout_bb_enter(entry);

    ctx.scope_in();
    for (ir_param, ast_param) in ctx.func_params().into_iter().zip(&self.func_f_params) {
      let ty = ctx.dfg_val_type(ir_param);
      let alloc = ctx.inst_alloc(ty, Some(format!("%{}", ast_param.ident)));
      ctx.inst_store(ir_param, alloc);
      ctx.symbol_add(&ast_param.ident, Symbol::Var(alloc))?;
    }

    self.block.generate(ctx)?;
    ctx.scope_out();

    // Ensure the last reachable basic block ends with a terminator.
    if ctx.bb_is_active() {
      match self.func_type {
        ast::VType::Int => {
          let zero = ctx.dfg_val_int(0);
          ctx.inst_ret(Some(zero));
        }
        ast::VType::Void => {
          ctx.inst_ret(None);
        }
      }
    }

    ctx.func_exit();
    Ok(())
  }
}

impl KoopaGenerator for ast::Block {
  type T = ();

  fn generate(&self, ctx: &mut Context) -> Result<Self::T> {
    for block_item in &self.block_items {
      if !ctx.bb_is_active() {
        break;
      }
      match block_item {
        ast::BlockItem::Decl(decl) => decl.generate(ctx)?,
        ast::BlockItem::Stmt(stmt) => stmt.generate(ctx)?,
      }
    }
    Ok(())
  }
}

fn eval_dims(dims: &[ast::Value], ctx: &Context) -> Result<Vec<usize>> {
  dims
    .iter()
    .map(|d| {
      let n = d.eval(ctx)?;
      if n <= 0 {
        Err(Error::InvalidArrayDim(n))
      } else {
        Ok(n as usize)
      }
    })
    .collect()
}

/// Builds a Koopa array type from outer-to-inner SysY dimensions.
/// E.g. `[2, 3, 4]` -> `[[[i32, 4], 3], 2]`.
fn build_array_type(dims: &[usize]) -> Type {
  dims
    .iter()
    .rev()
    .fold(Type::get_i32(), |acc, &len| Type::get_array(acc, len))
}

/// Flattens a SysY brace-enclosed initializer list into row-major order following
/// SysY sub-array alignment and zero-padding rules (`None` denotes a zero-padded slot).
fn flatten_init<'a>(list: &'a [ast::InitVal], dims: &[usize]) -> Result<Vec<Option<&'a ast::Value>>> {
  let total: usize = dims.iter().product();
  let mut out = Vec::with_capacity(total);

  for item in list {
    match item {
      ast::InitVal::Exp(exp) => {
        if out.len() >= total {
          return Err(Error::InvalidInitVal("too many initializers".into()));
        }
        out.push(Some(exp));
      }
      ast::InitVal::List(sub_list) => {
        // Align nested `{ ... }` to the largest sub-array boundary dividing `out.len()`.
        let sub_start = (1..dims.len())
          .find(|&i| {
            let sub_size: usize = dims[i..].iter().product();
            out.len() % sub_size == 0
          })
          .ok_or_else(|| Error::InvalidInitVal("misaligned nested initializer list".into()))?;
        let mut sub_flat = flatten_init(sub_list, &dims[sub_start..])?;
        if out.len() + sub_flat.len() > total {
          return Err(Error::InvalidInitVal("too many initializers".into()));
        }
        out.append(&mut sub_flat);
      }
    }
  }

  out.resize(total, None);
  Ok(out)
}

/// Recursively packs flat `i32` constants into nested Koopa `aggregate` / `zeroinit` values.
fn build_global_array_init(ctx: &mut Context, dims: &[usize], flat: &[i32]) -> ir::Value {
  if flat.iter().all(|&v| v == 0) {
    return ctx.global_val_zero(build_array_type(dims));
  }
  if dims.len() == 1 {
    let elems = flat.iter().map(|&v| ctx.global_val_int(v)).collect();
    ctx.global_val_aggregate(elems)
  } else {
    let chunk_size: usize = dims[1..].iter().product();
    let elems = flat
      .chunks(chunk_size)
      .map(|chunk| build_global_array_init(ctx, &dims[1..], chunk))
      .collect();
    ctx.global_val_aggregate(elems)
  }
}

/// Emits nested `getelemptr` + `store` instructions to initialize a local array on the stack.
fn emit_local_array_init(ctx: &mut Context, ptr: ir::Value, dims: &[usize], flat: &[ir::Value]) {
  if dims.len() == 1 {
    for (i, &val) in flat.iter().enumerate() {
      let idx = ctx.dfg_val_int(i as i32);
      let elem_ptr = ctx.inst_get_elem_ptr(ptr, idx);
      ctx.inst_store(val, elem_ptr);
    }
  } else {
    let chunk_size: usize = dims[1..].iter().product();
    for (i, chunk) in flat.chunks(chunk_size).enumerate() {
      let idx = ctx.dfg_val_int(i as i32);
      let sub_ptr = ctx.inst_get_elem_ptr(ptr, idx);
      emit_local_array_init(ctx, sub_ptr, &dims[1..], chunk);
    }
  }
}

/// Resolves an `LVal`'s indexed element pointer.
///
/// Array parameters live in local pointer slots (`**T`), so when indexed their first
/// subscript loads `*T` and advances with `getptr`; subsequent subscripts (and all
/// subscripts on regular arrays) use `getelemptr`.
fn gen_lval_ptr(l_val: &ast::LVal, base: ir::Value, ctx: &mut Context) -> Result<ir::Value> {
  let mut ptr = base;
  let mut indices = l_val.indices.iter();

  if let TypeKind::Pointer(inner) = ctx.dfg_val_type(base).kind() // unwrap slot pointer (*T -> T)
    && let TypeKind::Pointer(_) = inner.kind() // keep only array-param slots (**T); skips scalars & regular arrays
    && let Some(first_idx_exp) = indices.next() // keep only indexed accesses (p[i]...); skips bare `p` forwarding
  {
    ptr = ctx.inst_load(base);
    let idx = first_idx_exp.generate(ctx)?;
    ptr = ctx.inst_get_ptr(ptr, idx);
  }

  for idx_exp in indices {
    let idx = idx_exp.generate(ctx)?;
    ptr = ctx.inst_get_elem_ptr(ptr, idx);
  }
  Ok(ptr)
}

impl KoopaGenerator for ast::Decl {
  type T = ();

  fn generate(&self, ctx: &mut Context) -> Result<Self::T> {
    match self {
      ast::Decl::ConstDecl(const_decl) => match const_decl.b_type {
        ast::VType::Int => {
          for const_def in &const_decl.const_defs {
            if const_def.dims.is_empty() {
              let val = match &const_def.const_init_val {
                ast::InitVal::Exp(exp) => exp.eval(ctx)?,
                ast::InitVal::List(_) => {
                  return Err(Error::InvalidInitVal(
                    "brace initializer on scalar const".into(),
                  ));
                }
              };
              ctx.symbol_add(&const_def.ident, Symbol::Const(val))?;
            } else {
              let dims = eval_dims(&const_def.dims, ctx)?;
              let list = match &const_def.const_init_val {
                ast::InitVal::List(list) => list,
                ast::InitVal::Exp(_) => {
                  return Err(Error::InvalidInitVal(
                    "array const must be initialized with `{...}`".into(),
                  ));
                }
              };
              let flat: Vec<i32> = flatten_init(list, &dims)?
                .into_iter()
                .map(|opt| opt.map_or(Ok(0), |e| e.eval(ctx)))
                .collect::<Result<_>>()?;
              let ptr = if ctx.is_global() {
                let init = build_global_array_init(ctx, &dims, &flat);
                ctx.global_alloc(init, Some(format!("@{}", const_def.ident)))
              } else {
                let alloc = ctx.inst_alloc(build_array_type(&dims), Some(format!("@{}", const_def.ident)));
                let ir_vals: Vec<ir::Value> = flat.into_iter().map(|v| ctx.dfg_val_int(v)).collect();
                emit_local_array_init(ctx, alloc, &dims, &ir_vals);
                alloc
              };
              ctx.symbol_add(&const_def.ident, Symbol::ConstArray(ptr))?;
            }
          }
        }
        ast::VType::Void => return Err(Error::InvalidVoidType("const declaration".into())),
      },
      ast::Decl::VarDecl(var_decl) => match var_decl.b_type {
        ast::VType::Int => {
          for var_def in &var_decl.var_defs {
            if var_def.dims.is_empty() {
              if ctx.is_global() {
                // Global variables require compile-time constant initializers (default 0).
                let init = match &var_def.init_val {
                  None => 0,
                  Some(ast::InitVal::Exp(exp)) => exp.eval(ctx)?,
                  Some(ast::InitVal::List(_)) => {
                    return Err(Error::InvalidInitVal(
                      "brace initializer on scalar var".into(),
                    ));
                  }
                };
                let global = ctx.global_alloc_i32(init, Some(format!("@{}", var_def.ident)));
                ctx.symbol_add(&var_def.ident, Symbol::Var(global))?;
              } else {
                let init_val = match &var_def.init_val {
                  None => None,
                  Some(ast::InitVal::Exp(exp)) => Some(exp.generate(ctx)?),
                  Some(ast::InitVal::List(_)) => {
                    return Err(Error::InvalidInitVal(
                      "brace initializer on scalar var".into(),
                    ));
                  }
                };
                let alloc = ctx.inst_alloc(Type::get_i32(), Some(format!("@{}", var_def.ident)));
                if let Some(val) = init_val {
                  ctx.inst_store(val, alloc);
                }
                // Uninitialized local variables hold indeterminate values (reading before assignment is UB).
                ctx.symbol_add(&var_def.ident, Symbol::Var(alloc))?;
              }
            } else {
              let dims = eval_dims(&var_def.dims, ctx)?;
              let arr_ty = build_array_type(&dims);
              if ctx.is_global() {
                let init = match &var_def.init_val {
                  None => ctx.global_val_zero(arr_ty),
                  Some(ast::InitVal::List(list)) => {
                    let flat: Vec<i32> = flatten_init(list, &dims)?
                      .into_iter()
                      .map(|opt| opt.map_or(Ok(0), |e| e.eval(ctx)))
                      .collect::<Result<_>>()?;
                    build_global_array_init(ctx, &dims, &flat)
                  }
                  Some(ast::InitVal::Exp(_)) => {
                    return Err(Error::InvalidInitVal(
                      "array var must be initialized with `{...}`".into(),
                    ));
                  }
                };
                let global = ctx.global_alloc(init, Some(format!("@{}", var_def.ident)));
                ctx.symbol_add(&var_def.ident, Symbol::Var(global))?;
              } else {
                let alloc = ctx.inst_alloc(arr_ty, Some(format!("@{}", var_def.ident)));
                if let Some(init_val) = &var_def.init_val {
                  let list = match init_val {
                    ast::InitVal::List(list) => list,
                    ast::InitVal::Exp(_) => {
                      return Err(Error::InvalidInitVal(
                        "array var must be initialized with `{...}`".into(),
                      ));
                    }
                  };
                  let ir_vals: Vec<ir::Value> = flatten_init(list, &dims)?
                    .into_iter()
                    .map(|opt| match opt {
                      Some(e) => e.generate(ctx),
                      None => Ok(ctx.dfg_val_int(0)),
                    })
                    .collect::<Result<_>>()?;
                  emit_local_array_init(ctx, alloc, &dims, &ir_vals);
                }
                ctx.symbol_add(&var_def.ident, Symbol::Var(alloc))?;
              }
            }
          }
        }
        ast::VType::Void => return Err(Error::InvalidVoidType("var declaration".into())),
      },
    }
    Ok(())
  }
}

impl KoopaGenerator for ast::Stmt {
  type T = ();

  fn generate(&self, ctx: &mut Context) -> Result<Self::T> {
    match self {
      ast::Stmt::AssignStmt { l_val, exp } => {
        let base = match ctx
          .symbol_get(&l_val.ident)
          .ok_or_else(|| Error::UndefinedSymbol(l_val.ident.clone()))?
        {
          Symbol::Var(value) => value,
          Symbol::Const(_) | Symbol::ConstArray(_) => {
            return Err(Error::AssignToConst(l_val.ident.clone()));
          }
        };
        let dest = gen_lval_ptr(l_val, base, ctx)?;
        let val = exp.generate(ctx)?;
        ctx.inst_store(val, dest);
      }
      ast::Stmt::ExpStmt { exp } => {
        if let Some(exp) = exp {
          exp.generate(ctx)?;
        }
      }
      ast::Stmt::ReturnStmt { exp } => {
        let ret_val = exp.as_ref().map(|e| e.generate(ctx)).transpose()?;
        ctx.inst_ret(ret_val);
      }
      ast::Stmt::IfStmt {
        cond,
        then_stmt,
        else_stmt,
      } => {
        let cond = cond.generate(ctx)?;

        let id = ctx.next_if_stmt_id();
        let then_bb = ctx.dfg_bb_create(Some(format!("%if_then_{id}")));
        let else_bb = else_stmt
          .as_ref()
          .map(|_| ctx.dfg_bb_create(Some(format!("%if_else_{id}"))));
        let end_bb = ctx.dfg_bb_create(Some(format!("%if_end_{id}")));

        ctx.inst_branch(cond, then_bb, else_bb.unwrap_or(end_bb));

        ctx.layout_bb_enter(then_bb);
        then_stmt.generate(ctx)?;
        if ctx.bb_is_active() {
          ctx.inst_jump(end_bb);
        }

        if let (Some(else_bb), Some(else_stmt)) = (else_bb, else_stmt) {
          ctx.layout_bb_enter(else_bb);
          else_stmt.generate(ctx)?;
          if ctx.bb_is_active() {
            ctx.inst_jump(end_bb);
          }
        }

        // Only attach `end_bb` to Layout if at least one branch can reach it.
        if !ctx.dfg_bb_used_by_empty(end_bb) {
          ctx.layout_bb_enter(end_bb);
        }
      }
      ast::Stmt::WhileStmt { cond, body } => {
        let id = ctx.next_while_stmt_id();
        let cond_bb = ctx.dfg_bb_create(Some(format!("%while_cond_{id}")));
        let body_bb = ctx.dfg_bb_create(Some(format!("%while_body_{id}")));
        let end_bb = ctx.dfg_bb_create(Some(format!("%while_end_{id}")));

        ctx.inst_jump(cond_bb);

        ctx.layout_bb_enter(cond_bb);
        let cond = cond.generate(ctx)?;
        ctx.inst_branch(cond, body_bb, end_bb);

        ctx.layout_bb_enter(body_bb);
        ctx.loop_in(cond_bb, end_bb);
        body.generate(ctx)?;
        if ctx.bb_is_active() {
          ctx.inst_jump(cond_bb);
        }
        ctx.loop_out();

        ctx.layout_bb_enter(end_bb);
      }
      ast::Stmt::BreakStmt => {
        let target = ctx.loop_current().ok_or(Error::BreakOutsideLoop)?.end_bb;
        ctx.inst_jump(target);
      }
      ast::Stmt::ContinueStmt => {
        let target = ctx
          .loop_current()
          .ok_or(Error::ContinueOutsideLoop)?
          .cond_bb;
        ctx.inst_jump(target);
      }
      ast::Stmt::BlockStmt { block } => {
        ctx.scope_in();
        block.generate(ctx)?;
        ctx.scope_out();
      }
    }
    Ok(())
  }
}

impl ConstEval for ast::Value {
  fn eval(&self, ctx: &Context) -> Result<i32> {
    match self {
      ast::Value::ConstExp(val) => Ok(*val),
      ast::Value::LVal(l_val) => {
        if !l_val.indices.is_empty() {
          return Err(Error::NonConstExpr);
        }
        match ctx
          .symbol_get(&l_val.ident)
          .ok_or_else(|| Error::UndefinedSymbol(l_val.ident.clone()))?
        {
          Symbol::Const(val) => Ok(val),
          Symbol::Var(_) | Symbol::ConstArray(_) => Err(Error::NonConstExpr),
        }
      }
      ast::Value::UnaryExp { operand, operator } => {
        let val = operand.eval(ctx)?;
        Ok(match operator {
          ast::UnaryOperator::Add => val,
          ast::UnaryOperator::Sub => val.wrapping_neg(),
          ast::UnaryOperator::LogiNot => i32::from(val == 0),
        })
      }
      ast::Value::BinaryExp {
        operand_left,
        operand_right,
        operator,
      } => {
        match operator {
          ast::BinaryOperator::LogiAnd => {
            if operand_left.eval(ctx)? == 0 {
              return Ok(0);
            }
            return Ok(i32::from(operand_right.eval(ctx)? != 0));
          }
          ast::BinaryOperator::LogiOr => {
            if operand_left.eval(ctx)? != 0 {
              return Ok(1);
            }
            return Ok(i32::from(operand_right.eval(ctx)? != 0));
          }
          _ => {}
        }

        let lhs = operand_left.eval(ctx)?;
        let rhs = operand_right.eval(ctx)?;
        Ok(match operator {
          ast::BinaryOperator::Eq => i32::from(lhs == rhs),
          ast::BinaryOperator::Neq => i32::from(lhs != rhs),
          ast::BinaryOperator::Lt => i32::from(lhs < rhs),
          ast::BinaryOperator::Gt => i32::from(lhs > rhs),
          ast::BinaryOperator::Leq => i32::from(lhs <= rhs),
          ast::BinaryOperator::Geq => i32::from(lhs >= rhs),
          ast::BinaryOperator::Add => lhs.wrapping_add(rhs),
          ast::BinaryOperator::Sub => lhs.wrapping_sub(rhs),
          ast::BinaryOperator::Mul => lhs.wrapping_mul(rhs),
          ast::BinaryOperator::Div => {
            if rhs == 0 {
              return Err(Error::DivByZero);
            }
            lhs.wrapping_div(rhs)
          }
          ast::BinaryOperator::Mod => {
            if rhs == 0 {
              return Err(Error::DivByZero);
            }
            lhs.wrapping_rem(rhs)
          }
          ast::BinaryOperator::LogiAnd | ast::BinaryOperator::LogiOr => unreachable!(),
        })
      }
      ast::Value::FuncCall { .. } => Err(Error::NonConstExpr),
    }
  }
}

impl KoopaGenerator for ast::Value {
  type T = ir::Value;

  fn generate(&self, ctx: &mut Context) -> Result<Self::T> {
    match self {
      ast::Value::ConstExp(val) => Ok(ctx.dfg_val_int(*val)),
      ast::Value::LVal(l_val) => match ctx
        .symbol_get(&l_val.ident)
        .ok_or_else(|| Error::UndefinedSymbol(l_val.ident.clone()))?
      {
        Symbol::Const(val) => Ok(ctx.dfg_val_int(val)),
        Symbol::Var(base) | Symbol::ConstArray(base) => {
          let ptr = gen_lval_ptr(l_val, base, ctx)?;
          match ctx.dfg_val_type(ptr).kind() {
            TypeKind::Pointer(inner) if matches!(inner.kind(), TypeKind::Array(..)) => {
              // Array-to-pointer decay (e.g. passing an array or sub-array to a function).
              let zero = ctx.dfg_val_int(0);
              Ok(ctx.inst_get_elem_ptr(ptr, zero))
            }
            _ => Ok(ctx.inst_load(ptr)),
          }
        }
      },
      ast::Value::UnaryExp { operand, operator } => {
        let val = operand.generate(ctx)?;
        match operator {
          ast::UnaryOperator::Add => Ok(val),
          ast::UnaryOperator::Sub => {
            let zero = ctx.dfg_val_int(0);
            Ok(ctx.inst_binary(ir::BinaryOp::Sub, zero, val))
          }
          ast::UnaryOperator::LogiNot => {
            let zero = ctx.dfg_val_int(0);
            Ok(ctx.inst_binary(ir::BinaryOp::Eq, val, zero))
          }
        }
      }
      ast::Value::BinaryExp {
        operand_left,
        operand_right,
        operator,
      } => match operator.to_koopa_op() {
        Some(op) => {
          let lhs = operand_left.generate(ctx)?;
          let rhs = operand_right.generate(ctx)?;
          Ok(ctx.inst_binary(op, lhs, rhs))
        }
        None => {
          let lhs = operand_left.generate(ctx)?;
          // possible optimization:
          // if let ir::ValueKind::Integer(_) = ctx.dfg().value(lhs).kind() { ... }

          let res = ctx.inst_alloc(Type::get_i32(), None);
          let then_bb = ctx.dfg_bb_create(None);
          let end_bb = ctx.dfg_bb_create(None);
          match operator {
            ast::BinaryOperator::LogiOr => {
              // ir::BinaryOp::Or, res = 1; if lhs == 0: res = (rhs != 0)
              let one = ctx.dfg_val_int(1);
              ctx.inst_store(one, res);
              let neg_cond = lhs;
              ctx.inst_branch(neg_cond, end_bb, then_bb);
            }
            ast::BinaryOperator::LogiAnd => {
              // ir::BinaryOp::And, res = 0; if lhs != 0: res = (rhs != 0)
              let zero = ctx.dfg_val_int(0);
              ctx.inst_store(zero, res);
              let cond = lhs;
              ctx.inst_branch(cond, then_bb, end_bb);
            }
            _ => unreachable!(),
          };

          ctx.layout_bb_enter(then_bb);
          let rhs = operand_right.generate(ctx)?;
          // if ctx.bb_is_active() { // no ReturnStmt in Value
          let zero = ctx.dfg_val_int(0);
          let res_new = ctx.inst_binary(ir::BinaryOp::NotEq, rhs, zero);
          ctx.inst_store(res_new, res);
          ctx.inst_jump(end_bb);
          // }

          ctx.layout_bb_enter(end_bb);
          Ok(ctx.inst_load(res))
        }
      },
      ast::Value::FuncCall {
        ident,
        func_r_params,
      } => {
        let callee = ctx.func_get(ident)?;
        let args = func_r_params
          .iter()
          .map(|p| p.exp.generate(ctx))
          .collect::<Result<Vec<_>>>()?;
        Ok(ctx.inst_call(callee, args))
      }
    }
  }
}
