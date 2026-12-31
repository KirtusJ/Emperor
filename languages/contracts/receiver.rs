//! Reads a module from standard input. Status 0: every function in it holds. 1: not accepted, and why. 2: trouble with the input.
//! Nothing is loaded or run here.
#![forbid(unsafe_code)]
#![allow(dead_code)]
extern crate alloc;
mod arm;
mod check;
mod module;
mod sum;
mod x86;
use std::io::Read;
fn main() {
    let mut b = vec![];
    if std::io::stdin().lock().take(1 << 26).read_to_end(&mut b).is_err() || b.is_empty() { eprintln!("no input"); std::process::exit(2) }
    let Some(m) = module::Module::read(&b) else { eprintln!("this is not a module, or it was damaged"); std::process::exit(1) };
    if let Err((f, r)) = m.check() { eprintln!("{}: {:?} at {:#x}", m.names.get(f).map_or("", |n| n), r.why, r.at); std::process::exit(1) }
}
