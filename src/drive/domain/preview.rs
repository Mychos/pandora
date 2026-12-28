use std::sync::Arc;

use gpui::SharedString;

#[derive(Clone)]
pub enum Preview {
    Text {
        body: SharedString,
        truncated: bool,
    },
    Image {
        image: Arc<gpui::Image>,
        width: u32,
        height: u32,
    },
    Pdf {
        image: Arc<gpui::Image>,
        page: usize,
        pages: usize,
        width: u32,
        height: u32,
    },
    Audio {
        bytes: Arc<Vec<u8>>,
    },
    Unsupported(SharedString),
}
