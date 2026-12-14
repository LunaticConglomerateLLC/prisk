//! Writes the seed inputs of the `gitobjects` fuzz target into `<dir>/gitobjects/`.
//!
//!   cargo run --manifest-path fuzz/Cargo.toml --example write_git_seeds -- <dir>

use std::path::PathBuf;

#[path = "../../crates/prisk-git/tests/malformed/mod.rs"]
mod malformed;

fn main() -> std::io::Result<()> {
    let Some(dir) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: write_git_seeds <dir>");
        std::process::exit(2);
    };
    let target_dir = dir.join("gitobjects");
    std::fs::create_dir_all(&target_dir)?;
    for (index, seed) in malformed::seeds().iter().enumerate() {
        std::fs::write(target_dir.join(format!("seed-{index:02}")), seed)?;
    }
    Ok(())
}
