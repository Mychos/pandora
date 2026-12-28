pub struct Query {
    folded: String,
}

impl Query {
    pub fn new(input: &str) -> Self {
        let trimmed = input.trim();
        Self {
            folded: if trimmed.is_empty() {
                String::new()
            } else {
                trimmed.to_lowercase()
            },
        }
    }

    pub fn is_empty(&self) -> bool {
        self.folded.is_empty()
    }

    pub fn matches(&self, haystack: &str) -> bool {
        if self.folded.is_empty() {
            return true;
        }
        if haystack.is_ascii() {
            return self.folded.is_ascii()
                && contains_ascii(haystack.as_bytes(), self.folded.as_bytes());
        }
        haystack.to_lowercase().contains(&self.folded)
    }
}

fn contains_ascii(haystack: &[u8], needle: &[u8]) -> bool {
    let Some(&first) = needle.first() else {
        return true;
    };
    if needle.len() > haystack.len() {
        return false;
    }
    let last = haystack.len() - needle.len();
    let mut at = 0;
    while at <= last {
        if haystack[at].to_ascii_lowercase() == first
            && haystack[at..at + needle.len()]
                .iter()
                .zip(needle)
                .all(|(a, b)| a.to_ascii_lowercase() == *b)
        {
            return true;
        }
        at += 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_ascii_and_unicode_like_lowercase() {
        let ascii = Query::new("  GitHUB ");
        assert!(ascii.matches("github.com"));
        assert!(ascii.matches("MYSELF-GitHub"));
        assert!(!ascii.matches("git"));
        let unicode = Query::new("CAFÉ");
        assert!(unicode.matches("café"));
        assert!(!unicode.matches("cafe"));
        assert!(Query::new("  ").matches("anything"));
    }
}
