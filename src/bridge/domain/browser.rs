use super::*;
pub fn browser(caller: &str) -> (String, Option<String>) {
    if caller.starts_with("chrome-extension://") {
        (
            "Chromium browser".to_owned(),
            Some("Chrome, Brave or Edge".to_owned()),
        )
    } else if caller == "pandora@pandora.dev" {
        ("Firefox".to_owned(), None)
    } else if caller == UNKNOWN {
        ("Unnamed browser".to_owned(), None)
    } else {
        ("Browser".to_owned(), Some(caller.to_owned()))
    }
}
