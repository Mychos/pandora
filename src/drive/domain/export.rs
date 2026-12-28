pub fn export_name(name: &str, id: &str, neutral: bool) -> String {
    if !neutral {
        let cleaned: String = name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || ".-_ ".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        return if cleaned.trim().is_empty() {
            "pandora-file.bin".into()
        } else {
            cleaned.trim().to_owned()
        };
    }
    let digest = pandora_core::vault::crypto::digest(id.as_bytes());
    let ext = std::path::Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("bin");
    format!("pandora-{}.{ext}", &digest[..8])
}
