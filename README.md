# filecheck

`filecheck` records a SHA-256 hash for every regular file in a folder and its subfolders. `init` saves a JSON map of relative paths to hashes in the target folder's `baseline.json`. `verify` compares the current files with that map. Both commands skip the generated baseline and symbolic links.

## Build and demo in PowerShell

Run these commands from the project directory with Rust and Cargo installed. If `files` already exists, replace `./files` throughout the demo with an unused folder name.

```powershell
cargo check
cargo build

New-Item -ItemType Directory -Path ./files
Set-Content -LiteralPath ./files/notes.txt -Value 'Original notes'
Set-Content -LiteralPath ./files/old.txt -Value 'Old file'
cargo run -- init ./files

Set-Content -LiteralPath ./files/notes.txt -Value 'Updated notes'
Remove-Item -LiteralPath ./files/old.txt
Set-Content -LiteralPath ./files/new.txt -Value 'New file'
cargo run -- verify ./files
```

```text
Added new.txt
Modified notes.txt
Deleted old.txt
```

If every file matches the saved baseline, `verify` prints `No changes detected`. Run `init` again when you want to save the current state as a new baseline.
