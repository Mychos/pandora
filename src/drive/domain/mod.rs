mod cached;
mod classify;
mod export;
mod limits;
mod load;
mod pdf;
mod preview;
mod projection;

use classify::{as_text, extension, image_format, is_archive, is_audio, is_video};
use limits::{PDF_H, PDF_W};
use pdf::render_pdf;

pub use cached::{CachedPreview, preview_key};
pub use classify::{FileKind, file_kind, file_kind_by_name};
pub use export::export_name;
pub use limits::{PREVIEW_LIMIT, TEXT_LIMIT};
pub use load::{load_pdf_page, load_preview};
pub use preview::Preview;
pub use projection::{DriveCache, DriveKind, DriveRow, DriveTreeCache, DriveTreeRow};
