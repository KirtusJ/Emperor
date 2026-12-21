use crate::{Abi, Error, Reason, MAX_BODY};

const SYSV: &[u8] = &[0x48, 0x89, 0xf9, 0x44, 0x0f, 0xb6, 0xd2, 0x89, 0xf2];
const WINDOWS: &[u8] = &[0x45, 0x0f, 0xb6, 0xd0];
const START: &[u8] = &[0x31, 0xc0, 0x45, 0x31, 0xc9, 0x41, 0x39, 0xd1, 0x73];
const LOAD: &[u8] = &[0x46, 0x0f, 0xb6, 0x04, 0x09];
const LOOP: &[u8] = &[0x41, 0xff, 0xc1, 0x41, 0x39, 0xd1, 0x72];
const FINISH: &[u8] = &[0x49, 0xc1, 0xe2, 0x20, 0x4c, 0x09, 0xd0, 0xc3];

pub(super) fn envelope(abi: Abi, image: &[u8]) -> Result<(&[u8], usize), Error> {
    let entry = match abi {
        Abi::SystemV => SYSV,
        Abi::Windows => WINDOWS,
    };
    let forward = entry.len() + START.len();
    let load = forward + 1;
    let body = load + LOAD.len();
    let fixed = body + LOOP.len() + 1 + FINISH.len();
    if !(fixed + 6..=fixed + MAX_BODY).contains(&image.len()) {
        return Err(Error {
            offset: 0,
            reason: Reason::Length,
        });
    }
    let width = image.len() - fixed;
    let tail = body + width;
    let back = tail + LOOP.len();
    let finish = back + 1;

    for (at, expected, reason) in [
        (0, entry, Reason::Entry),
        (entry.len(), START, Reason::Control),
        (load, LOAD, Reason::Control),
        (tail, LOOP, Reason::Control),
        (finish, FINISH, Reason::Exit),
    ] {
        if let Some(delta) = image[at..].iter().zip(expected).position(|(a, b)| a != b) {
            return Err(Error {
                offset: at + delta,
                reason,
            });
        }
    }
    for (at, to) in [(forward, finish), (back, load)] {
        let target = (at + 1) as i32 + i32::from(image[at] as i8);
        if target != to as i32 {
            return Err(Error {
                offset: at,
                reason: Reason::Displacement,
            });
        }
    }
    Ok((&image[body..tail], body))
}
