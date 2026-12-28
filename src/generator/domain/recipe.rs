pub const MIN_LEN: usize = 8;
pub const MAX_LEN: usize = 64;

const LOWER: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const UPPER: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &[u8] = b"0123456789";
const SYMBOLS: &[u8] = b"!@#$%^&*()-_=+[]{};:,.?";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recipe {
    pub len: usize,
    pub upper: bool,
    pub lower: bool,
    pub digits: bool,
    pub symbols: bool,
}

impl Default for Recipe {
    fn default() -> Self {
        Self {
            len: 20,
            upper: true,
            lower: true,
            digits: true,
            symbols: true,
        }
    }
}

impl Recipe {
    pub fn classes(&self) -> Vec<&'static [u8]> {
        let mut out = Vec::new();
        if self.lower {
            out.push(LOWER);
        }
        if self.upper {
            out.push(UPPER);
        }
        if self.digits {
            out.push(DIGITS);
        }
        if self.symbols {
            out.push(SYMBOLS);
        }
        out
    }
}
