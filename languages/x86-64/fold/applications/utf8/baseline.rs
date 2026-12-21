//! EF01 feasibility control. All programs here enter only the model.
mod contract;
use emperor_fold::{check, Abi};

fn main() {
    // Count bytes outside 80..BF and forget all history. Exact on valid UTF-8.
    let trial = [
        0x45, 0x0f, 0xb6, 0xd0, 0x31, 0xc0, 0x45, 0x31, 0xc9, 0x41, 0x39, 0xd1, 0x73, 0x1f, 0x46,
        0x0f, 0xb6, 0x04, 0x09, 0x41, 0x80, 0xe0, 0xc0, 0x41, 0x80, 0xf8, 0x80, 0x41, 0x0f, 0x95,
        0xc0, 0x44, 0x01, 0xc0, 0x45, 0x31, 0xd2, 0x41, 0xff, 0xc1, 0x41, 0x39, 0xd1, 0x72, 0xe1,
        0x49, 0xc1, 0xe2, 0x20, 0x4c, 0x09, 0xd0, 0xc3,
    ];
    let short = check(Abi::Windows, &trial).unwrap();
    let count = |s: &[u8]| short.model(s, 0).unwrap().count;
    let mut valid = 0;
    for c in (0..=0x10ffff).filter_map(char::from_u32) {
        let mut storage = [0; 4];
        let bytes = c.encode_utf8(&mut storage).as_bytes();
        assert_eq!(count(bytes), 1);
        assert_eq!(contract::scan(bytes, 0), 1);
        valid += 1;
    }
    assert_eq!(valid, 1112064);
    let missing = (0..=255u8).filter(|&b| count(&[b]) != 1).count();
    assert_eq!(missing, 64);
    assert_eq!(count(&[0x80]), 0);
    assert_eq!(contract::scan(&[0x80], 0), 1);
    // No sum of independent per-byte costs can implement this requirement.
    let units = |x: &[u8]| String::from_utf8_lossy(x).chars().count();
    assert_eq!(
        (units(&[194]), units(&[128]), units(&[194, 128])),
        (1, 1, 1)
    );
    let table = contract::table();
    let arg = std::env::args_os().nth(1).expect("fresh FT01 output path");
    use std::io::Write;
    std::fs::File::create_new(arg)
        .unwrap()
        .write_all(&table)
        .unwrap();
    println!(
        "valid scalars {valid}, wrong singletons {missing}, receiver bytes {}",
        table.len()
    );
}
