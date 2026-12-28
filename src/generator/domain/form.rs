use super::*;
use zeroize::Zeroizing;
#[derive(Default)]
pub struct Form {
    pub recipe: Recipe,
    pub last: Recipe,
    pub out: Zeroizing<String>,
    pub entry: Option<String>,
}
