use super::ast;
use crate::{Error, Result};
use context::{Context, Symbol};
use koopa::ir::{self, types::Type};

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
      .map(|param| match param.b_type {
        ast::VType::Int => Ok((Some(format!("@{}", param.ident)), ir::Type::get_i32())),
        ast::VType::Void => Err(Error::InvalidVoidType(param.ident.clone())),
      })
      .collect::<Result<Vec<_>>>()?;
    ctx.func_enter(&self.ident, params, func_type)?;

    let entry = ctx.dfg_bb_create(Some("%entry".into()));
    ctx.layout_bb_enter(entry);

    ctx.scope_in();
    for (ir_param, ast_param) in ctx.func_params().into_iter().zip(&self.func_f_params) {
      let ty = match ast_param.b_type {
        ast::VType::Int => Type::get_i32(),
        ast::VType::Void => return Err(Error::InvalidVoidType(ast_param.ident.clone())),
      };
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

impl KoopaGenerator for ast::Decl {
  type T = ();

  fn generate(&self, ctx: &mut Context) -> Result<Self::T> {
    match self {
      ast::Decl::ConstDecl(const_decl) => match const_decl.b_type {
        ast::VType::Int => {
          for const_def in &const_decl.const_defs {
            if !const_def.dims.is_empty() {
              todo!("lv9 const array decl");
            }
            let val = match &const_def.const_init_val {
              ast::InitVal::Exp(exp) => exp.eval(ctx)?,
              ast::InitVal::List(_) => todo!("lv9 const array init list"),
            };
            ctx.symbol_add(&const_def.ident, Symbol::Const(val))?;
          }
        }
        ast::VType::Void => return Err(Error::InvalidVoidType("const declaration".into())),
      },
      ast::Decl::VarDecl(var_decl) => match var_decl.b_type {
        ast::VType::Int => {
          for var_def in &var_decl.var_defs {
            if !var_def.dims.is_empty() {
              todo!("lv9 var array decl");
            }
            if ctx.is_global() {
              // Global variables require compile-time constant initializers (default 0).
              let init = match &var_def.init_val {
                None => 0,
                Some(ast::InitVal::Exp(exp)) => exp.eval(ctx)?,
                Some(ast::InitVal::List(_)) => todo!("lv9 global array init list"),
              };
              let global = ctx.global_alloc_i32(init, Some(format!("@{}", var_def.ident)));
              ctx.symbol_add(&var_def.ident, Symbol::Var(global))?;
            } else {
              let init_val = match &var_def.init_val {
                None => None,
                Some(ast::InitVal::Exp(exp)) => Some(exp.generate(ctx)?),
                Some(ast::InitVal::List(_)) => todo!("lv9 local array init list"),
              };
              let alloc = ctx.inst_alloc(Type::get_i32(), Some(format!("@{}", var_def.ident)));
              if let Some(val) = init_val {
                ctx.inst_store(val, alloc);
              }
              // Uninitialized local variables hold indeterminate values (reading before assignment is UB).
              ctx.symbol_add(&var_def.ident, Symbol::Var(alloc))?;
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
        if !l_val.indices.is_empty() {
          todo!("lv9 array element assignment");
        }
        let dest = match ctx
          .symbol_get(&l_val.ident)
          .ok_or_else(|| Error::UndefinedSymbol(l_val.ident.clone()))?
        {
          Symbol::Var(value) => value,
          Symbol::Const(_) => return Err(Error::AssignToConst(l_val.ident.clone())),
        };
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
          todo!("lv9 const array element eval");
        }
        match ctx
          .symbol_get(&l_val.ident)
          .ok_or_else(|| Error::UndefinedSymbol(l_val.ident.clone()))?
        {
          Symbol::Const(val) => Ok(val),
          Symbol::Var(_) => Err(Error::NonConstExpr),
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
      ast::Value::LVal(l_val) => {
        if !l_val.indices.is_empty() {
          todo!("lv9 array element load");
        }
        match ctx
          .symbol_get(&l_val.ident)
          .ok_or_else(|| Error::UndefinedSymbol(l_val.ident.clone()))?
        {
          Symbol::Const(val) => Ok(ctx.dfg_val_int(val)),
          Symbol::Var(alloc) => Ok(ctx.inst_load(alloc)),
        }
      }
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
