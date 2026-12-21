"""Check that invalid examples fail for the intended reason without linking."""

from argparse import ArgumentParser
import json
from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory

ROOT = "use emperor_grouped::{Accelerated, Bmi2, Binding};\n"
POS = """
pub fn attempt(b:Binding<'_>) {
    if let Some(cpu)=Bmi2::detect(){
        let _ = Accelerated::four(cpu,b);
    }
}
"""
NEG = {
    "E0423": "pub fn forge(){ let _ = Bmi2(std::marker::PhantomData); }",
    "E0308": "pub fn skip(b:Binding<'_>){ let _ = Accelerated::four(true,b); }",
    "E0277": "pub fn move_check(){fn cross<T: Send>() {} cross::<Bmi2>();}",
    "E0616": "pub fn seed(x: &mut emperor_grouped::Cursor<'_>){ x.view.state = 3; }",
}


def test(d, lib, snippet, reason=None):
    f = d / "example.rs"
    f.write_text(ROOT + snippet, encoding="utf-8")
    cmd = ["rustc", "--edition=2021", "--crate-type=lib", "--emit=metadata",
           "--error-format=json", "-Aunused_imports", "-L", "dependency="+str(lib),
           "--extern", "emperor_grouped="+str(lib/"libemperor_grouped.rlib"),
           str(f), "--out-dir", str(d)]
    p = run(cmd, capture_output=True, timeout=40)
    codes = [(json.loads(row).get("code") or {}).get("code") for row in p.stderr.splitlines()]
    if (reason is None and p.returncode != 0) or (reason and
            (p.returncode == 0 or [c for c in codes if c] != [reason])):
        raise ValueError((reason, codes, p.stderr[:220]))


def main():
    p = ArgumentParser()
    p.add_argument("lib_dir", type=Path)
    lib = p.parse_args().lib_dir.resolve(strict=True)
    with TemporaryDirectory() as d:
        test(Path(d), lib, POS)
        for code, snippet in NEG.items():
            test(Path(d), lib, snippet, code)
    print("one accepted call, four refusals at the expected type boundary")


if __name__ == "__main__":
    main()
