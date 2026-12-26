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

fn json_esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

const USAGE: &str = "usage: sigmaos-grub [--json] [--dry-run] <command> [args]\n\
commands:\n\
  add <id> <title> <kernel> <initrd> <options>\n\
  list\n\
  get <id>\n\
  set-default <id>\n\
  export [file]       Write grub.cfg (default: stdout)\n\
  path\n\
  --version, -V | --help, -h";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let raw_args: Vec<String> = env::args().skip(1).collect();
    if raw_args.is_empty() {
        eprintln!("{USAGE}");
        std::process::exit(2);
    }
    if raw_args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return Ok(());
    }
    if raw_args.iter().any(|a| a == "--version" || a == "-V") {
        println!("sigmaos-grub {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    let json = raw_args.iter().any(|a| a == "--json");
    let dry_run = raw_args.iter().any(|a| a == "--dry-run");
    let args: Vec<String> = raw_args
        .into_iter()
        .filter(|a| a != "--json" && a != "--dry-run")
        .collect();
    if args.is_empty() {
        eprintln!("{USAGE}");
        std::process::exit(2);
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
            if !dry_run {
                save(&cfg)?;
            }
            if json {
                println!(
                    "{{\"action\":\"add\",\"id\":\"{}\",\"dry_run\":{dry_run}}}",
                    json_esc(&args[1])
                );
            } else if dry_run {
                println!("dry-run: entry '{}' validated", args[1]);
            } else {
                println!("entry '{}' added", args[1]);
            }
        }
        "list" => {
            let cfg = load();
            if json {
                let items: Vec<String> = cfg
                    .list_entries()
                    .iter()
                    .map(|e| {
                        format!(
                            "{{\"id\":\"{}\",\"title\":\"{}\",\"kernel\":\"{}\"}}",
                            json_esc(&e.id),
                            json_esc(&e.title),
                            json_esc(&e.kernel)
                        )
                    })
                    .collect();
                println!("{{\"entries\":[{}]}}", items.join(","));
            } else {
                for entry in cfg.list_entries() {
                    println!("{}: {} ({})", entry.id, entry.title, entry.kernel);
                }
            }
        }
        "get" => {
            if args.len() != 2 {
                return Err("usage: sigmaos-grub get <id>".into());
            }
            let cfg = load();
            if let Some(entry) = cfg.get_entry(&args[1]) {
                if json {
                    println!(
                        "{{\"id\":\"{}\",\"title\":\"{}\",\"kernel\":\"{}\",\"initrd\":\"{}\",\"options\":\"{}\"}}",
                        json_esc(&entry.id),
                        json_esc(&entry.title),
                        json_esc(&entry.kernel),
                        json_esc(&entry.initrd),
                        json_esc(&entry.options)
                    );
                } else {
                    println!("id: {}", entry.id);
                    println!("title: {}", entry.title);
                    println!("kernel: {}", entry.kernel);
                    println!("initrd: {}", entry.initrd);
                    println!("options: {}", entry.options);
                }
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
            if !dry_run {
                save(&cfg)?;
            }
            if json {
                println!(
                    "{{\"action\":\"set-default\",\"id\":\"{}\",\"dry_run\":{dry_run}}}",
                    json_esc(&args[1])
                );
            } else {
                println!("default entry set to '{}'", args[1]);
            }
        }
        "export" => {
            let cfg = load();
            let text = cfg.to_grub_cfg();
            if args.len() > 1 {
                if !dry_run {
                    fs::write(&args[1], &text)?;
                }
                if dry_run {
                    println!("dry-run: would write {} ({} bytes)", args[1], text.len());
                } else {
                    println!("wrote {}", args[1]);
                }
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
