use super::*;
use pandora_core::vault::crypto::random_bytes;
use zeroize::Zeroizing;
pub fn generate(recipe: &Recipe) -> Zeroizing<String> {
    let classes = recipe.classes();
    if classes.is_empty() || recipe.len == 0 {
        return Zeroizing::new(String::new());
    }
    let mut alphabet: Vec<u8> = classes.iter().flat_map(|c| c.iter().copied()).collect();
    alphabet.sort_unstable();
    alphabet.dedup();
    let mut out = Vec::with_capacity(recipe.len);
    for class in &classes {
        if out.len() == recipe.len {
            break;
        }
        out.push(class[unbiased(class.len())]);
    }
    while out.len() < recipe.len {
        out.push(alphabet[unbiased(alphabet.len())]);
    }
    for i in (1..out.len()).rev() {
        let j = unbiased(i + 1);
        out.swap(i, j);
    }
    Zeroizing::new(String::from_utf8(out).expect("Ascii alphabet"))
}

fn unbiased(n: usize) -> usize {
    let limit = 256 - (256 % n);
    loop {
        let b = random_bytes::<1>()[0] as usize;
        if b < limit {
            return b % n;
        }
    }
}
