//! FT01 reader. The receivers parse the original bytes again for themselves.
pub struct Policy {
    pub states: usize,
    pub cell: Vec<[(u8, bool); 256]>,
    /// Inputs with the same column in every row.
    pub class: [u8; 256],
    pub classes: usize,
}

impl Policy {
    pub fn read(raw: &[u8]) -> Option<Self> {
        let [b'F', b'T', b'0', b'1', last, runs @ ..] = raw else {
            return None;
        };
        let states = usize::from(*last) + 1;
        let mut cell = vec![[(0, false); 256]; states];
        let mut runs = runs.chunks_exact(3);
        for row in &mut cell {
            let mut at = 0;
            while at < 256 {
                let run = runs.next()?;
                let end = usize::from(run[0]) + 1;
                if end <= at || run[1] > *last || run[2] > 1 {
                    return None;
                }
                row[at..end].fill((run[1], run[2] == 1));
                at = end;
            }
        }
        if runs.next().is_some() || !runs.remainder().is_empty() {
            return None;
        }
        let (mut class, mut names) = ([0; 256], vec![]);
        for x in 0..256 {
            let column: Vec<_> = cell.iter().map(|r| r[x]).collect();
            let i = names.iter().position(|c| *c == column).unwrap_or_else(|| {
                names.push(column);
                names.len() - 1
            });
            class[x] = i as u8;
        }
        Some(Self {
            states,
            cell,
            class,
            classes: names.len(),
        })
    }
}
