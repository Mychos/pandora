use pandora::drive::domain::{Preview, load_pdf_page, load_preview};
use pandora_core::vault::model::{Entry, File, Vault};

fn with_file(name: &str, bytes: &[u8]) -> (Vault, File) {
    let mut vault = Vault::new("Preview");
    let file = File::new(name.to_owned(), bytes.to_vec(), 1);
    vault.drive.push(Entry::File(file.clone()));
    (vault, file)
}

#[test]
fn pdf_and_audio_previews_load_from_box_bytes() {
    let pdf = std::fs::read("tests/preview.pdf").expect("pdf fixture");
    let (vault, file) = with_file("preview.pdf", &pdf);
    match load_preview(&vault, &file).data {
        Preview::Pdf {
            page,
            pages,
            width,
            height,
            ..
        } => {
            assert_eq!(page, 0);
            assert!(pages >= 1);
            assert!(width > 0 && height > 0);
        }
        _ => panic!("pdf did not render to an image preview"),
    }
    assert!(matches!(
        load_pdf_page(&vault, &file, 0).data,
        Preview::Pdf { page: 0, .. }
    ));

    let audio = std::fs::read("tests/audio.mp3").expect("audio fixture");
    let (vault, file) = with_file("audio.mp3", &audio);
    match load_preview(&vault, &file).data {
        Preview::Audio { bytes } => assert_eq!(bytes.len(), audio.len()),
        _ => panic!("audio was not classified as an audio preview"),
    }

    let (vault, file) = with_file("clip.mp4", b"\0\0\0\x18ftypmp42");
    match load_preview(&vault, &file).data {
        Preview::Unsupported(message) => assert!(message.contains("video")),
        _ => panic!("video should report no preview"),
    }
}
