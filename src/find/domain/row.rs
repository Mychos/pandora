#[derive(Clone)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub detail: String,
    pub kind: Option<pandora_core::vault::model::Kind>,
    pub segments: Vec<(String, bool)>,
}

/// Splits `name` into runs, each marked when the query reached it: a word that
/// appears whole is lit where it sits, and a word typed with gaps lights the
/// letters it picked, so the palette shows why a row matched.
pub fn highlight(name: &str, query: &str) -> Vec<(String, bool)> {
    let chars: Vec<char> = name.chars().collect();
    let lower: Vec<char> = chars
        .iter()
        .map(|c| c.to_lowercase().next().unwrap_or(*c))
        .collect();
    let mut hits = vec![false; chars.len()];
    for token in query.split_whitespace() {
        let need: Vec<char> = token
            .chars()
            .map(|c| c.to_lowercase().next().unwrap_or(c))
            .collect();
        if need.is_empty() || need.len() > lower.len() {
            continue;
        }
        if let Some(start) = lower
            .windows(need.len())
            .position(|window| window == need.as_slice())
        {
            for hit in &mut hits[start..start + need.len()] {
                *hit = true;
            }
            continue;
        }
        let mut picked = Vec::with_capacity(need.len());
        let mut at = 0;
        for want in &need {
            match lower[at..].iter().position(|c| c == want) {
                Some(offset) => {
                    at += offset;
                    picked.push(at);
                    at += 1;
                }
                None => {
                    picked.clear();
                    break;
                }
            }
        }
        for index in picked {
            hits[index] = true;
        }
    }
    let mut segments: Vec<(String, bool)> = Vec::new();
    for (index, ch) in chars.into_iter().enumerate() {
        let hit = hits[index];
        match segments.last_mut() {
            Some((text, same)) if *same == hit => text.push(ch),
            _ => segments.push((ch.to_string(), hit)),
        }
    }
    segments
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marked(name: &str, query: &str) -> String {
        highlight(name, query)
            .into_iter()
            .map(|(text, hit)| if hit { format!("[{text}]") } else { text })
            .collect()
    }

    #[test]
    fn a_highlight_lights_what_matched_and_nothing_else() {
        assert_eq!(marked("GitHub", "git"), "[Git]Hub");
        assert_eq!(marked("GitHub", "ghb"), "[G]it[H]u[b]");
        assert_eq!(marked("GitHub recovery", "rec"), "GitHub [rec]overy");
        assert_eq!(marked("GitHub", "zzz"), "GitHub");
    }
}
