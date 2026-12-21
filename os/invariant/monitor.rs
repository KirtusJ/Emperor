//! An abstract interpreter for the page monitor. All bytes are data.
//! Scope: the fixed real-mode entry and the narrow grammar below. Any
//! unsupported instruction, unknown address, or invalid return is an error.

use splendida::invariant::Next;

pub const SIZE: usize = 183;
pub const FIRST: u8 = 10;
const ENTRY: &[u8; FIRST as usize] = &[
    0x31, 0xc0, // xor ax, ax
    0x8e, 0xd8, // mov ds, ax
    0x8e, 0xd0, // mov ss, ax
    0xbc, 0x00, 0x7c, // mov sp, 7c00h
    0xfb, // sti
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    Length,
    Entry,
    Outside(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Target,
    DataRead,
    DataWrite,
    Service,
    Depth,
    Pop,
    Return,
}

// Tracked facts are positive guarantees. Unknown promises nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bx {
    Unknown,
    Page,    // BH = 7Eh
    Console, // BX = 0007h
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ah {
    Unknown,
    Key,   // AH = 0
    Video, // AH = 0Eh
}

// Implicit SS and DS bases are zero after ENTRY. Nothing in the grammar
// changes them. The live stack is modeled by five tagged words, bottom at
// index zero. A return tag is a code offset, independent of CS alias.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Word {
    Empty,
    Saved,
    To(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub pc: u8,
    bx: Bx,
    ah: Ah,
    stack: [Word; 5],
}

pub const START: State = State {
    pc: FIRST,
    bx: Bx::Unknown,
    ah: Ah::Key,
    stack: [Word::Empty; 5],
};

impl State {
    pub fn depth(self) -> usize {
        self.stack.iter().take_while(|&&w| w != Word::Empty).count()
    }

    fn push(&mut self, value: Word) -> Result<(), Fault> {
        let depth = self.depth();
        *self.stack.get_mut(depth).ok_or(Fault::Depth)? = value;
        Ok(())
    }

    fn pop(&mut self) -> Word {
        if let Some(top) = self.depth().checked_sub(1) {
            core::mem::replace(&mut self.stack[top], Word::Empty)
        } else {
            Word::Empty
        }
    }

    // Witness data only. 0 = no stack, base 256 with the top word least
    // significant. Tag 1 denotes saved data. Return sites are at least 10.
    pub fn fields(self) -> (u8, u8, u8, u64) {
        let stack = self.stack.into_iter().fold(0u64, |v, w| match w {
            Word::Empty => v,
            Word::Saved => v * 256 + 1,
            Word::To(pc) => v * 256 + u64::from(pc),
        });
        (self.pc, self.bx as u8, self.ah as u8, stack)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Plain,
    SetBx(u16),
    SetBh(u8),
    SetAh(u8),
    LoseAh,
    ChangeBl,
    ChangeBh,
    Load,
    Store,
    PushAx,
    PopAx,
    Call(i16),
    Ret,
    Branch(i8),
    Jump(i8),
    Key,
    Video,
}

// An encoding enters this table only if we account for its effects on
// instructions, data, stack, DS/SS, BX and AH. Flags are not tracked:
// *both* outcomes of every conditional branch are possible in this model.
fn decode(code: &[u8], query: bool) -> Option<(u8, Op)> {
    use Op::*;
    Some(match *code {
        // Only the query profile admits these two writes to AL. Neither
        // changes AH or any tracked part of the abstract state.
        [0x88, 0xf0 | 0xd0, ..] if query => (2, Plain),
        [0xbb, lo, hi, ..] => (3, SetBx(u16::from_le_bytes([lo, hi]))),
        [0xb7, k, ..] => (2, SetBh(k)),
        [0xb4, k, ..] => (2, SetAh(k)),
        [0x30, 0xe4, ..] => (2, SetAh(0)), // xor ah,ah
        [0x89, 0xf0, ..] => (2, LoseAh), // mov ax,si
        [0x88, 0xf3, ..] | [0xfe, 0xc3, ..] => (2, ChangeBl),
        [0xfe, 0xc7, ..] => (2, ChangeBh),
        [0x8a, 0x07, ..] => (2, Load), // mov al,[bx]
        [0x88, 0x17, ..] => (2, Store), // mov [bx],dl
        [0xc6, 0x07, _, ..] => (3, Store), // mov byte [bx],imm8
        [0x50, ..] => (1, PushAx),
        [0x58, ..] => (1, PopAx),
        [0xe8, lo, hi, ..] => (3, Call(i16::from_le_bytes([lo, hi]))),
        [0xc3, ..] => (1, Ret),
        [0x72 | 0x74..=0x77, rel, ..] => (2, Branch(rel as i8)),
        [0xeb, rel, ..] => (2, Jump(rel as i8)),
        [0xcd, 0x16, ..] => (2, Key),
        [0xcd, 0x10, ..] => (2, Video),
        // mov al/cl,imm8; cmp/sub/and/sbb al,imm8
        [0xb0 | 0xb1 | 0x3c | 0x2c | 0x24 | 0x1c, _, ..] => (2, Plain),
        [0x31, 0xd2 | 0xf6, ..] // xor dx,dx or si,si
        | [0x88, 0xd6 | 0xe0, ..] // mov dh,dl or al,ah
        | [0xfe, 0xc6 | 0xc0, ..] // inc dh or al
        | [0xd2, 0xe2 | 0xe8, ..] // shl dl,cl or shr al,cl
        | [0x08, 0xc2, ..] // or dl,al
        | [0x01, 0xc6, ..] => (2, Plain), // add si,ax
        [0x2f, ..] => (1, Plain), // das
        _ => return None,
    })
}

/// The receiver picks the grammar statically. A submitted length never selects it.
pub type Program = Monitor<SIZE>;

pub struct Monitor<const N: usize> {
    at: [Option<(u8, Op)>; N],
}

impl<const N: usize> Monitor<N> {
    pub fn parse(code: &[u8]) -> Result<Self, DecodeError> {
        if (N != SIZE && N != 199) || code.len() != N {
            return Err(DecodeError::Length);
        }
        if !code.starts_with(ENTRY) {
            return Err(DecodeError::Entry);
        }
        let mut at = [None; N];
        let mut pc = FIRST;
        while (pc as usize) < N {
            let insn = decode(&code[pc as usize..], N == 199).ok_or(DecodeError::Outside(pc))?;
            at[pc as usize] = Some(insn);
            pc += insn.0;
        }
        Ok(Self { at })
    }

    pub fn instruction(&self, pc: u8) -> Option<(u8, Op)> {
        self.at.get(usize::from(pc)).copied().flatten()
    }

    fn target(&self, pc: u8, displacement: i16) -> Result<u8, Fault> {
        let dest = i32::from(pc) + i32::from(displacement);
        let pos = u8::try_from(dest).map_err(|_| Fault::Target)?;
        self.instruction(pos).ok_or(Fault::Target)?;
        Ok(pos)
    }

    /// Conservatively inspect one node. A successor PC must be a decoded
    /// boundary after startup. Reject even a representable wrap of 16-bit IP.
    pub fn step(&self, mut s: State) -> Result<Next<State>, Fault> {
        use Op::*;
        let (len, op) = self.instruction(s.pc).ok_or(Fault::Target)?;
        let after = s.pc + len;
        let mut offset = 0;
        match op {
            Plain => {}
            SetBx(7) => s.bx = Bx::Console,
            SetBx(0x7e00..=0x7eff) | SetBh(0x7e) => s.bx = Bx::Page,
            SetBx(_) | SetBh(_) | ChangeBh => s.bx = Bx::Unknown,
            ChangeBl => {
                if s.bx != Bx::Page {
                    s.bx = Bx::Unknown;
                }
            }
            SetAh(0) => s.ah = Ah::Key,
            SetAh(0x0e) => s.ah = Ah::Video,
            SetAh(_) | LoseAh => s.ah = Ah::Unknown,
            Load if s.bx != Bx::Page => return Err(Fault::DataRead),
            Store if s.bx != Bx::Page => return Err(Fault::DataWrite),
            Load | Store => {}
            PushAx => s.push(Word::Saved)?,
            PopAx => {
                if s.pop() != Word::Saved {
                    return Err(Fault::Pop);
                }
                s.ah = Ah::Unknown;
            }
            Call(d) => {
                s.push(Word::To(self.target(after, 0)?))?;
                offset = d;
            }
            Ret => match s.pop() {
                Word::To(pc) => {
                    s.pc = self.target(pc, 0)?;
                    return Ok(Next::One(s));
                }
                _ => return Err(Fault::Return),
            },
            Branch(d) => {
                let other = State {
                    pc: self.target(after, i16::from(d))?,
                    ..s
                };
                s.pc = self.target(after, 0)?;
                return Ok(Next::Both(s, other));
            }
            Jump(d) => offset = i16::from(d),
            Key | Video => {
                match op {
                    Key if s.ah == Ah::Key && s.depth() == 0 => {}
                    Video if s.ah == Ah::Video && s.bx == Bx::Console => {}
                    _ => return Err(Fault::Service),
                }
                // Five live words at most, plus the three-word INT frame.
                // This excludes additional firmware and interrupt stack use.
                // If execution resumes we require the expected CS:IP and
                // restoration of SS:SP, DS, code and all live stack words.
                // Data integrity and output require additional assumptions.
                s.bx = Bx::Unknown;
                s.ah = Ah::Unknown;
            }
        }
        s.pc = self.target(after, offset)?;
        Ok(Next::One(s))
    }
}
