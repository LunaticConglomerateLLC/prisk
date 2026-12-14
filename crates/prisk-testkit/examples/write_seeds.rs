//! Writes the seed inputs of each fuzz target into `<dir>/<target>/`.
//!
//!   cargo run -p prisk-testkit --example `write_seeds` -- <dir>

use std::path::PathBuf;

use prisk_testkit::untrusted::{seeds, Target};

fn main() -> std::io::Result<()> {
    let Some(dir) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: write_seeds <dir>");
        std::process::exit(2);
    };
    for target in Target::ALL {
        let target_dir = dir.join(target.name());
        std::fs::create_dir_all(&target_dir)?;
        for (index, seed) in seeds(target).iter().enumerate() {
            std::fs::write(target_dir.join(format!("seed-{index:02}")), seed)?;
        }
    }
    Ok(())
}
