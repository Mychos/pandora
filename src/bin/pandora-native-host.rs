fn main() {
    if let Err(e) = pandora::bridge::host::run() {
        eprintln!("pandora native host: {e}");
        std::process::exit(1);
    }
}
