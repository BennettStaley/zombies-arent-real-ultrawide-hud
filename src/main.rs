mod layout;
mod patch;

use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::{env, fs, io::Write, path::Path};

const GAME: &str = "zombies-arent-real.exe";
const STOCK: &str = "17b9c52ab8ca3577616e0ac2da0bc701a0d21cb5e8ca14cf0b03ec76c847a6f8";
const BACKUP: &str = "original-17b9c52a.exe.bak";

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn create(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = fs::File::create_new(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    ensure!(fs::read(path)? == bytes, "File verification failed");
    Ok(())
}

fn replace(game: &Path, expected: &[u8], new: &[u8]) -> Result<()> {
    let tmp = game.with_file_name(format!("centered-hud-{}.tmp", std::process::id()));
    create(&tmp, new)?;
    let result = (|| -> Result<()> {
        ensure!(
            fs::read(game)? == expected,
            "Game changed during the operation"
        );
        fs::rename(&tmp, game).context("Close the game before changing the HUD")?;
        ensure!(fs::read(game)? == new, "Installed file verification failed");
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

fn main() -> Result<()> {
    let action = env::args().nth(1).unwrap_or_else(|| "status".into());
    ensure!(
        matches!(action.as_str(), "install" | "restore" | "status"),
        "Usage: centered-hud.exe [install|restore|status]"
    );
    let here = env::current_exe()?;
    let dir = here.parent().context("Missing mod folder")?;
    let game = dir.parent().context("Missing game folder")?.join(GAME);
    let backup = dir.join(BACKUP);
    let current = fs::read(&game).with_context(|| format!("Expected {}", game.display()))?;
    let original = if backup.try_exists()? {
        fs::read(&backup)?
    } else {
        current.clone()
    };
    ensure!(
        hash(&original) == STOCK,
        "Unsupported game build or invalid backup. Nothing changed."
    );
    let modified = patch::build(&original)?;
    let installed = current == modified;
    ensure!(
        installed || current == original,
        "Game updated or modified by another tool (SHA-256 {}). Nothing changed.",
        hash(&current)
    );

    match action.as_str() {
        "install" if !installed => {
            if !backup.try_exists()? {
                create(&backup, &original)?;
            }
            ensure!(fs::read(&backup)? == original, "Backup verification failed");
            replace(&game, &original, &modified)?;
            println!(
                "Centered HUD installed. Original saved to {}",
                backup.display()
            );
        }
        "restore" if installed => {
            replace(&game, &modified, &original)?;
            println!("Restored the original game.");
        }
        "install" | "restore" | "status" => {
            println!(
                "Centered HUD is {}.",
                if installed { "installed" } else { "off" }
            );
            println!("Game SHA-256 {}", hash(&current));
        }
        _ => bail!("Unknown command"),
    }
    Ok(())
}
