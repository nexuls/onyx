//! Reads the icons of real programs, to see whether they are found and how long it takes.
//! Without a helper, so only for files that you trust. Each picture goes into the folder.
//!
//! `cargo run --release -p onyx-preview --features test-support --example read_icon -- folder a.apk b.exe`

use std::path::Path;
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args_os().skip(1);
    let folder = arguments.next().ok_or("where to?")?;
    for file in arguments {
        let start = Instant::now();
        let found = onyx_preview::testing::picture(Path::new(&file), 256);
        let time = start.elapsed();
        let name = Path::new(&file).file_name().unwrap_or(&file);
        let name = name.to_string_lossy();
        match found {
            Ok((width, height, pixels)) => {
                println!("{name}: {width} × {height}, {time:.0?}");
                let to = Path::new(&folder).join(format!("{name}.png"));
                image::save_buffer(to, &pixels, width, height, image::ColorType::Rgba8)?;
            }
            Err(reason) => println!("{name}: {reason}, {time:.0?}"),
        }
    }
    Ok(())
}
