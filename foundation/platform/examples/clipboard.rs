//! Tries the file clipboard by hand: `copy <paths>`, `cut <paths>` or `paste`.
//!
//! Copied files stay available until Enter is pressed.

use onyx_core::{AbsPath, NonEmpty};
use onyx_platform::clipboard::{FileClip, FileClipboard, Intent};

fn main() {
    env_logger::init();
    let mut arguments = std::env::args().skip(1);
    let command = arguments.next();
    let clipboard = FileClipboard::default();
    let intent = match command.as_deref() {
        Some("copy") => Intent::Copy,
        Some("cut") => Intent::Move,
        _ => {
            println!("{:?}", clipboard.read());
            return;
        }
    };
    let items = arguments.filter_map(|path| AbsPath::parse(path).ok());
    let Some(items) = NonEmpty::from_items(items) else {
        println!("give absolute paths");
        return;
    };
    println!("{:?}", clipboard.write(&FileClip { intent, items }));
    let _ = std::io::stdin().read_line(&mut String::new());
}
