//! One persistent adjacent-pair counter. The caller supplies the state of each request.
use std::io::{self, Read, Write};

const LIMIT: usize = 1 << 20;
const PAIR: [u16; 2] = [/*PAIR*/ 256, 256];

fn count(data: &[u8], a: u8, b: u8, initial: u8) -> (u32, u8) {
    let Some(&first) = data.first() else {
        return (0, initial);
    };
    let mut hits = u32::from((initial == 1) & (first == b));
    for w in data.windows(2) {
        // At most one hit per byte, including the boundary. LIMIT fits in u32.
        hits = hits.wrapping_add(u32::from((w[0] == a) & (w[1] == b)));
    }
    (hits, u8::from(data.last() == Some(&a)))
}

fn main() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut buffer = vec![0u8; LIMIT];
    let mut header = [0u8; 7];
    loop {
        let n = input.read(&mut header)?;
        if n == 0 {
            return Ok(());
        }
        input.read_exact(&mut header[n..])?;
        let [x, y, initial, l0, l1, l2, l3] = header;
        let len = u32::from_le_bytes([l0, l1, l2, l3]) as usize;
        if initial > 1 || len > LIMIT {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let (a, b) = if PAIR == [256, 256] {
            (x, y)
        } else {
            if [u16::from(x), u16::from(y)] != PAIR {
                return Err(io::ErrorKind::InvalidData.into());
            }
            (PAIR[0] as u8, PAIR[1] as u8)
        };
        let data = &mut buffer[..len];
        input.read_exact(data)?;
        let (hits, state) = count(data, a, b, initial);
        let [c0, c1, c2, c3] = hits.to_le_bytes();
        output.write_all(&[c0, c1, c2, c3, state])?;
        output.flush()?;
    }
}
