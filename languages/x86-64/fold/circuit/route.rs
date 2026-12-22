//! Host for synchronous, single-byte FT01 gates. No submitted code runs.
//! The same checked graph supports a fixed native leaf and a data-only control.
#![forbid(unsafe_code)]

use emperor_linked::{Abi, Aligned, Binding, Layout};
use splendida::fold::circuit::{
    self, Graph, Node, CELLS, FIRST_REGISTER, MAX_NODES, MAX_OUTPUTS, MAX_REGISTERS, MAX_TABLES,
};
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Route,
    Policy,
    Binding,
    Claim(circuit::Error),
    Frame,
    Execution,
}

#[derive(Debug)]
pub struct Proposal {
    calls: Vec<Node>,
    pins: Vec<u16>,
    witness: Vec<u16>,
    rows: Vec<[u8; CELLS]>,
}

fn expand(p: &[u8]) -> Result<[u8; CELLS], Error> {
    // Untrusted derivation. The checker recomputes these bytes from FT01.
    if p.get(..5) != Some(b"FT01\x07") || p.len() > 5 + 8 * 256 * 3 {
        return Err(Error::Policy);
    }
    let mut data = [0; CELLS];
    let (mut q, mut low) = (0, 0);
    let (runs, rest) = p[5..].as_chunks::<3>();
    for &[end, next, emit] in runs {
        let until = usize::from(end) + 1;
        if until <= low || q >= 8 || next >= 8 || emit > 1 {
            return Err(Error::Policy);
        }
        for i in low..until {
            data[8 * i + q] = next << 3 | emit << 6;
        }
        low = until;
        if low == 256 {
            low = 0;
            q += 1;
        }
    }
    if q != 8 || !rest.is_empty() {
        return Err(Error::Policy);
    }
    Ok(data)
}

impl Proposal {
    /// Use only identical gates with identical ordered arguments. Routing
    /// is a proposal, not the authority for which graph was intended.
    pub fn make(policies: &[&[u8]], g: Graph<'_>, share: bool) -> Result<Self, Error> {
        if policies.is_empty()
            || policies.len() > MAX_TABLES
            || g.registers > MAX_REGISTERS
            || g.calls.len() > MAX_NODES
            || g.outputs.len() > MAX_OUTPUTS
        {
            return Err(Error::Route);
        }
        let rows = policies
            .iter()
            .map(|p| expand(p))
            .collect::<Result<Vec<_>, _>>()?;
        let mut calls = Vec::new();
        let mut known = BTreeMap::new();
        let mut witness = Vec::new();
        let base = FIRST_REGISTER + g.registers;
        let mut wire: Vec<u16> = (0..base as u16).collect();
        for n in g.calls {
            let fix = |arg| wire.get(usize::from(arg)).copied().ok_or(Error::Route);
            let key = Node {
                gate: n.gate,
                seed: fix(n.seed)?,
                input: fix(n.input)?,
            };
            let k = if share {
                known.get(&key).copied()
            } else {
                None
            }
            .unwrap_or_else(|| {
                let id = calls.len() as u16;
                known.insert(key, id);
                calls.push(key);
                id
            });
            witness.push(k);
            let slot = base as u16 + 2 * k;
            wire.extend([slot, slot + 1]);
        }
        let pins = g
            .outputs
            .iter()
            .map(|&v| wire.get(usize::from(v)).copied().ok_or(Error::Route))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            calls,
            pins,
            witness,
            rows,
        })
    }

    /// The receiver supplies the contract again. Every dependency, lane,
    /// observation and row is checked, even when the proposal shares calls.
    pub fn bind<'a>(
        &'a self,
        policies: &[&'a [u8]],
        source: Graph<'_>,
        abi: Abi,
        storage: &'a mut [Aligned<CELLS>],
    ) -> Result<Bound<'a>, Error> {
        let target = Graph {
            calls: &self.calls,
            registers: source.registers,
            outputs: &self.pins,
        };
        let claim = circuit::check(policies, source, target, &self.rows, &self.witness)
            .map_err(Error::Claim)?;
        if storage.len() != policies.len() {
            return Err(Error::Binding);
        }
        let mut native = Vec::with_capacity(storage.len());
        for ((table, aligned), &p) in self.rows.iter().zip(storage).zip(policies) {
            aligned.0 = *table;
            native
                .push(Binding::check(Layout::P64, abi, p, &aligned.0).map_err(|_| Error::Binding)?);
        }
        Ok(Bound { claim, native })
    }
}

pub struct Bound<'a> {
    claim: circuit::Checked<'a>,
    native: Vec<Binding<'a>>,
}

#[derive(Clone, Copy, Default)]
struct Slot {
    key: Option<(u8, u8)>,
    value: (u8, u8),
}

pub struct Session<'a, const DATA: bool, const CACHE: bool> {
    plan: &'a Bound<'a>,
    wires: Vec<u8>,
    previous: Vec<Slot>,
}

impl<'a> Bound<'a> {
    pub fn calls(&self) -> usize {
        self.claim.graph().calls.len()
    }
    pub fn session<const DATA: bool, const CACHE: bool>(&self) -> Session<'_, DATA, CACHE> {
        Session {
            plan: self,
            wires: vec![0; self.claim.scratch()],
            previous: vec![Slot::default(); self.calls()],
        }
    }
}

impl<const DATA: bool, const CACHE: bool> Session<'_, DATA, CACHE> {
    /// The session cannot change graph, table, or native entry. The cache
    /// key includes both inputs. Do not use this shortcut for secret data.
    /// DATA is a host reference, without a fence. All native misses use P64F.
    /// A rejected call leaves the caller's output untouched.
    pub fn evaluate(
        &mut self,
        event: u8,
        registers: &[u8],
        output: &mut [u8],
    ) -> Result<usize, Error> {
        let g = self.plan.claim.graph();
        if registers.len() != g.registers
            || output.len() != g.outputs.len()
            || registers.iter().any(|&x| x > 7)
        {
            return Err(Error::Frame);
        }
        let base = FIRST_REGISTER + g.registers;
        let w = &mut self.wires;
        w[0] = event;
        w[1..FIRST_REGISTER].copy_from_slice(&[0, 1, 2, 3, 4, 5, 6, 7]);
        w[FIRST_REGISTER..base].copy_from_slice(registers);
        let mut executed = 0;
        for (i, n) in g.calls.iter().enumerate() {
            let q = w[usize::from(n.seed)];
            let x = w[usize::from(n.input)];
            let gate = usize::from(n.gate);
            let slot = &mut self.previous[i];
            let pair = if CACHE && slot.key == Some((q, x)) {
                slot.value
            } else {
                let result = if DATA {
                    let v = self.plan.claim.rows()[gate][8 * usize::from(x) + usize::from(q)];
                    ((v >> 3) & 7, v >> 6)
                } else {
                    let (a, b) = self.plan.native[gate]
                        .step(q, x)
                        .map_err(|_| Error::Execution)?;
                    (a, u8::from(b))
                };
                if CACHE {
                    *slot = Slot {
                        key: Some((q, x)),
                        value: result,
                    };
                }
                executed += 1;
                result
            };
            w[base + 2 * i] = pair.0;
            w[base + 2 * i + 1] = pair.1;
        }
        for (o, &v) in output.iter_mut().zip(g.outputs) {
            *o = w[usize::from(v)];
        }
        Ok(executed)
    }
}
