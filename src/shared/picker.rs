#[cfg(not(target_os = "android"))]
pub use rfd::FileDialog;

#[cfg(target_os = "android")]
pub use mobile::FileDialog;
#[cfg(target_os = "android")]
mod mobile {
    use std::path::{Path, PathBuf};
    pub struct FileDialog {
        mime: &'static str,
        name: String,
    }
    impl FileDialog {
        pub fn new() -> Self {
            Self {
                mime: "*/*",
                name: String::new(),
            }
        }
        pub fn add_filter(mut self, _label: &str, ext: &[&str]) -> Self {
            if ext.contains(&"png") {
                self.mime = "image/*";
            }
            self
        }
        pub fn pick_file(self) -> Option<PathBuf> {
            pandora_core::shared::android::text_with("pick", self.mime)
                .ok()
                .flatten()
                .map(PathBuf::from)
        }
        pub fn pick_files(self) -> Option<Vec<PathBuf>> {
            self.pick_file().map(|p| vec![p])
        }
        pub fn pick_folder(self) -> Option<PathBuf> {
            pandora_core::shared::android::text("treeOpen")
                .ok()
                .flatten()
                .map(PathBuf::from)
        }
        pub fn set_directory(self, _dir: &Path) -> Self {
            self
        }
        pub fn set_file_name(mut self, name: &str) -> Self {
            self.name = name.to_owned();
            self
        }
        pub fn save_file(self) -> Option<PathBuf> {
            let name = Path::new(&self.name).file_name()?.to_owned();
            Some(pandora_core::vault::store::data_dir().join(name))
        }
    }
}
