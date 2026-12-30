use super::*;
pub(super) fn extension(name: &str) -> String {
    name.rsplit('.').next().unwrap_or_default().to_lowercase()
}

pub(super) fn is_code(name: &str) -> bool {
    matches!(
        extension(name).as_str(),
        "rs" | "js"
            | "jsx"
            | "mjs"
            | "cjs"
            | "ts"
            | "tsx"
            | "py"
            | "rb"
            | "go"
            | "java"
            | "kt"
            | "c"
            | "h"
            | "cpp"
            | "hpp"
            | "cs"
            | "php"
            | "sh"
            | "bash"
            | "zsh"
            | "sql"
            | "html"
            | "htm"
            | "css"
            | "scss"
            | "xml"
            | "svg"
            | "yaml"
            | "yml"
            | "toml"
            | "ini"
            | "cfg"
            | "json"
            | "lua"
            | "dart"
            | "swift"
            | "zig"
            | "tex"
            | "proto"
            | "graphql"
            | "dockerfile"
            | "makefile"
    )
}

pub(super) fn is_audio(name: &str) -> bool {
    matches!(
        extension(name).as_str(),
        "mp3" | "wav" | "flac" | "ogg" | "oga"
    )
}

pub(super) fn is_video(name: &str) -> bool {
    matches!(
        extension(name).as_str(),
        "mp4" | "m4v" | "mov" | "webm" | "mkv" | "avi" | "wmv" | "flv" | "mpg" | "mpeg"
    )
}

pub(super) fn is_archive(name: &str) -> bool {
    matches!(
        extension(name).as_str(),
        "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "lz4" | "cab"
    )
}

pub(super) fn as_text(data: &[u8]) -> Option<(&str, bool)> {
    let head = &data[..data.len().min(TEXT_LIMIT)];
    let text = match std::str::from_utf8(head) {
        Ok(text) => text,
        Err(e) if e.error_len().is_none() => std::str::from_utf8(&head[..e.valid_up_to()]).ok()?,
        Err(_) => return None,
    };
    if text.contains('\0') {
        return None;
    }
    Some((text, data.len() > text.len()))
}

pub(super) fn image_format(format: image::ImageFormat) -> Option<gpui::ImageFormat> {
    match format {
        image::ImageFormat::Png => Some(gpui::ImageFormat::Png),
        image::ImageFormat::Jpeg => Some(gpui::ImageFormat::Jpeg),
        image::ImageFormat::WebP => Some(gpui::ImageFormat::Webp),
        image::ImageFormat::Gif => Some(gpui::ImageFormat::Gif),
        image::ImageFormat::Bmp => Some(gpui::ImageFormat::Bmp),
        image::ImageFormat::Tiff => Some(gpui::ImageFormat::Tiff),
        image::ImageFormat::Ico => Some(gpui::ImageFormat::Ico),
        image::ImageFormat::Pnm => Some(gpui::ImageFormat::Pnm),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FileKind {
    Image,
    Text,
    Audio,
    Video,
    Archive,
    Code,
    Other,
}

pub fn file_kind_by_name(name: &str) -> FileKind {
    if is_audio(name) {
        FileKind::Audio
    } else if is_video(name) {
        FileKind::Video
    } else if is_archive(name) {
        FileKind::Archive
    } else if is_code(name) {
        FileKind::Code
    } else if matches!(
        extension(name).as_str(),
        "txt" | "md" | "markdown" | "log" | "csv" | "tsv" | "rst"
    ) {
        FileKind::Text
    } else {
        FileKind::Other
    }
}

pub fn file_kind(name: &str, data: &[u8]) -> FileKind {
    if matches!(
        image::guess_format(data),
        Ok(image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::WebP)
    ) {
        FileKind::Image
    } else if data.starts_with(b"%PDF-") {
        FileKind::Text
    } else if is_audio(name) {
        FileKind::Audio
    } else if is_video(name) {
        FileKind::Video
    } else if is_archive(name) {
        FileKind::Archive
    } else if is_code(name) {
        FileKind::Code
    } else if as_text(data).is_some() {
        FileKind::Text
    } else {
        FileKind::Other
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn card_kind_checks_content_before_extension() {
        assert_eq!(
            file_kind("report.pdf", b"\x89PNG\r\n\x1a\n"),
            FileKind::Image
        );
        assert_eq!(file_kind("README", b"hello"), FileKind::Text);
        assert_eq!(file_kind("file.txt", &[0, 1]), FileKind::Other);
        assert_eq!(file_kind("video.MP4", b"test"), FileKind::Video);
    }
}
