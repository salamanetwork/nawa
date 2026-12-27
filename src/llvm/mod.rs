// LLVM IR as text, written from NIR (docs/LLVM.md), and the clang call that
// makes it a program
pub mod link;
#[cfg(test)]
mod tests;

use crate::nir::{BlockId, Callee, Function, Module, Op, Terminator, Type};
use std::fmt::Write;

fn unsupported(line: usize, what: &str) -> String {
    format!("line {line}: not supported by 'nawa build' yet: {what}")
}

/// The whole program: what the script at "entry" reaches, and "main"
pub fn emit(module: &Module, entry: usize) -> Result<String, String> {
    let mut out = String::from(
        "declare void @nawa_rt_start()\ndeclare void @nawa_rt_finish()\n",
    );
    let mut written = vec![false; module.functions.len()];
    let mut waiting = vec![entry];
    while let Some(index) = waiting.pop() {
        if !std::mem::replace(&mut written[index], true) {
            function(&mut out, &module.functions[index], index, &mut waiting)?;
        }
    }
    let _ = write!(
        out,
        "\ndefine i32 @main() {{\n  call void @nawa_rt_start()\n  call void @nawa_f{entry}()\n  \
         call void @nawa_rt_finish()\n  ret i32 0\n}}\n",
    );
    Ok(out)
}

fn function(
    out: &mut String,
    f: &Function,
    index: usize,
    waiting: &mut Vec<usize>,
) -> Result<(), String> {
    let line = f.blocks.first().map_or(0, |b| b.line);
    if f.external {
        return Err(unsupported(line, &f.name));
    }
    if !f.params.is_empty() || f.returns != Type::Void {
        return Err(unsupported(line, "parameters and results"));
    }
    // LLVM's first block cannot be jumped to; NIR's can
    let _ = write!(out, "\ndefine internal void @nawa_f{index}() {{\nstart:\n  br label %b0\n");
    for (number, block) in f.blocks.iter().enumerate() {
        let _ = writeln!(out, "b{number}:");
        for inst in &block.code {
            match &inst.op {
                Op::Call(Callee::Function(to), args) if args.is_empty() && inst.result.is_none() => {
                    let _ = writeln!(out, "  call void @nawa_f{to}()");
                    waiting.push(*to);
                }
                other => return Err(unsupported(inst.line, &what(other))),
            }
        }
        match &block.end {
            Some(Terminator::Jump(BlockId(to))) => {
                let _ = writeln!(out, "  br label %b{to}");
            }
            Some(Terminator::Return(None)) => out.push_str("  ret void\n"),
            _ => return Err(unsupported(block.line, "this kind of control flow")),
        }
    }
    out.push_str("}\n");
    Ok(())
}

// What to call an instruction in the message
fn what(op: &Op) -> String {
    match op {
        Op::Native(name, _) => format!("'{name}'"),
        Op::Const(_) | Op::Load(_) | Op::Store(..) => "values and variables".into(),
        Op::New(_) => "class".into(),
        Op::Call(..) => "calls with values".into(),
        _ => "this statement".into(),
    }
}
