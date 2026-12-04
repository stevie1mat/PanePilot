mod command;
mod geometry;
#[cfg(target_os = "macos")]
mod mac;
mod model;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--parse") {
        match command::parse(&args[2..].join(" ")) {
            Ok(c) => println!("{c:?}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1)
            }
        }
        return;
    }
    #[cfg(target_os = "macos")]
    unsafe {
        mac::run();
    }
    #[cfg(not(target_os = "macos"))]
    eprintln!("PanePilot requires macOS.");
}
