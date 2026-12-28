use std::path::Path;
#[derive(Default)]
pub struct WelcomeForm {
    pub name: String,
    pub path: String,
    pub path_locked: bool,
}

impl WelcomeForm {
    pub fn follow(&mut self) {
        if self.path_locked {
            return;
        }
        let Some(file) = pandora_core::vault::store::file_name(&self.name) else {
            return;
        };
        let dir = Path::new(&self.path)
            .parent()
            .filter(|d| !d.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(pandora_core::vault::store::data_dir);
        self.path = dir.join(file).display().to_string();
    }
}

#[derive(Default)]
pub struct AuthState {
    pub unlock_path: String,
    pub unlock_focus: bool,
    pub welcome: WelcomeForm,
    pub code_shown: Option<zeroize::Zeroizing<String>>,
    pub recent_search: String,
}
