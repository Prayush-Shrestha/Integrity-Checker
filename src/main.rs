use clap::{Parser, Subcommand};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const BASELINE_FILE: &str = "baseline.json";
type Snapshot = BTreeMap<String, String>;

#[derive(Parser)]
#[command(about = "Check a folder for added, modified, or deleted files")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Save the current file hashes to baseline.json.
    Init { folder: PathBuf },
    /// Compare current file hashes with the saved baseline.
    Verify { folder: PathBuf },
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> Result<(), String> {
    let (folder, verify) = match command {
        Command::Init { folder } => (folder, false),
        Command::Verify { folder } => (folder, true),
    };

    match fs::metadata(&folder) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => return Err(format!("'{}' is not a folder", folder.display())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(format!("folder '{}' does not exist", folder.display()));
        }
        Err(error) => return Err(format!("cannot access '{}': {error}", folder.display())),
    }

    let baseline_path = folder.join(BASELINE_FILE);
    if verify {
        let json = fs::read_to_string(&baseline_path).map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                format!(
                    "no baseline at '{}'. Run `cargo run -- init \"{}\"` first.",
                    baseline_path.display(),
                    folder.display()
                )
            } else {
                format!("cannot read '{}': {error}", baseline_path.display())
            }
        })?;
        let baseline: Snapshot = serde_json::from_str(&json)
            .map_err(|error| format!("invalid baseline '{}': {error}", baseline_path.display()))?;
        let current = scan(&folder, &baseline_path)?;
        print_changes(&baseline, &current);
    } else {
        let snapshot = scan(&folder, &baseline_path)?;
        let json = serde_json::to_string_pretty(&snapshot)
            .map_err(|error| format!("cannot encode baseline: {error}"))?;
        fs::write(&baseline_path, json + "\n")
            .map_err(|error| format!("cannot write '{}': {error}", baseline_path.display()))?;
        println!("Saved baseline to {}", baseline_path.display());
    }

    Ok(())
}

fn scan(folder: &Path, baseline_path: &Path) -> Result<Snapshot, String> {
    let mut snapshot = BTreeMap::new();
    let mut folders = vec![folder.to_path_buf()];

    while let Some(directory) = folders.pop() {
        let entries = fs::read_dir(&directory)
            .map_err(|error| format!("cannot scan '{}': {error}", directory.display()))?;

        for entry in entries {
            let entry = entry.map_err(|error| {
                format!("cannot read an entry in '{}': {error}", directory.display())
            })?;
            let path = entry.path();
            if path == baseline_path {
                continue;
            }

            let file_type = entry
                .file_type()
                .map_err(|error| format!("cannot inspect '{}': {error}", path.display()))?;
            if file_type.is_dir() {
                folders.push(path);
            } else if file_type.is_file() {
                let relative = path
                    .strip_prefix(folder)
                    .map_err(|error| error.to_string())?;
                let relative = relative.to_str().ok_or_else(|| {
                    format!("file path '{}' is not valid Unicode", path.display())
                })?;
                let hash = hash_file(&path)
                    .map_err(|error| format!("cannot hash '{}': {error}", path.display()))?;
                snapshot.insert(relative.replace(std::path::MAIN_SEPARATOR, "/"), hash);
            }
        }
    }

    Ok(snapshot)
}

fn hash_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    // Stream the file into the hasher without loading it all into memory.
    io::copy(&mut file, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}

fn print_changes(baseline: &Snapshot, current: &Snapshot) {
    if baseline == current {
        println!("No changes detected");
        return;
    }

    for (path, hash) in current {
        match baseline.get(path) {
            None => println!("Added {path}"),
            Some(previous) if previous != hash => println!("Modified {path}"),
            Some(_) => {}
        }
    }

    for path in baseline.keys() {
        if !current.contains_key(path) {
            println!("Deleted {path}");
        }
    }
}
