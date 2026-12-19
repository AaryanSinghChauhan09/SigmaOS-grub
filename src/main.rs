// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! sigmaos-grub CLI — GRUB bootloader configuration manager.

use std::env;
use std::fs;
use std::path::PathBuf;

fn state_path() -> PathBuf {
    dirs::state_dir()
        .map(|p| p.join("sigmaos/grub.json"))
        .unwrap_or_else(|| PathBuf::from("/var/lib/sigmaos/grub.json"))
}

fn load() -> sigmaos_grub::GrubConfig {
    let path = state_path();
    if path.exists() {
        let raw = fs::read_to_string(&path).unwrap_or_default();
        sigmaos_grub::GrubConfig::from_json(&raw).unwrap_or_default()
    } else {
        sigmaos_grub::GrubConfig::new()
    }
}

fn save(cfg: &sigmaos_grub::GrubConfig) -> Result<(), Box<dyn std::error::Error>> {
    let path = state_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, cfg.to_json()?)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: sigmaos-grub <command> [args]");
        eprintln!("commands:");
        eprintln!("  add <id> <title> <kernel> <initrd> <options>");
        eprintln!("  list");
        eprintln!("  get <id>");
        eprintln!("  set-default <id>");
        eprintln!("  export [file]       Write grub.cfg (default: stdout)");
        eprintln!("  path");
        std::process::exit(2);
    }
    if args[0] == "--help" || args[0] == "-h" {
        println!("usage: sigmaos-grub <add|list|get|set-default|export|path>");
        return Ok(());
    }

    match args[0].as_str() {
        "add" => {
            if args.len() < 6 {
                return Err(
                    "usage: sigmaos-grub add <id> <title> <kernel> <initrd> <options>".into(),
                );
            }
            let entry = sigmaos_grub::BootEntry {
                id: args[1].clone(),
                title: args[2].clone(),
                kernel: args[3].clone(),
                initrd: args[4].clone(),
                options: args[5].clone(),
            };
            let mut cfg = load();
            cfg.add_entry(entry)?;
            save(&cfg)?;
            println!("entry '{}' added", args[1]);
        }
        "list" => {
            let cfg = load();
            for entry in cfg.list_entries() {
                println!("{}: {} ({})", entry.id, entry.title, entry.kernel);
            }
        }
        "get" => {
            if args.len() != 2 {
                return Err("usage: sigmaos-grub get <id>".into());
            }
            let cfg = load();
            if let Some(entry) = cfg.get_entry(&args[1]) {
                println!("id: {}", entry.id);
                println!("title: {}", entry.title);
                println!("kernel: {}", entry.kernel);
                println!("initrd: {}", entry.initrd);
                println!("options: {}", entry.options);
            } else {
                eprintln!("entry '{}' not found", args[1]);
                std::process::exit(1);
            }
        }
        "set-default" => {
            if args.len() != 2 {
                return Err("usage: sigmaos-grub set-default <id>".into());
            }
            let mut cfg = load();
            cfg.set_default(&args[1])?;
            save(&cfg)?;
            println!("default entry set to '{}'", args[1]);
        }
        "export" => {
            let cfg = load();
            let text = cfg.to_grub_cfg();
            if args.len() > 1 {
                fs::write(&args[1], &text)?;
                println!("wrote {}", args[1]);
            } else {
                print!("{text}");
            }
        }
        "path" => {
            println!("{}", state_path().display());
        }
        _ => return Err(format!("unknown command: {}", args[0]).into()),
    }
    Ok(())
}
