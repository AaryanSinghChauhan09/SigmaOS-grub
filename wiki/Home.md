# SigmaOS-grub

GRUB bootloader configuration manager

**Status:** Beta · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `bootloader`, `boot-entries`, `sigmaos-grub`
- **Depends on:** `SigmaOS-system`

## Overview

GRUB bootloader configuration manager for SigmaOS — manages boot entries,
kernel parameters, and generates `grub.cfg` output.

- **Category:** Utilities
- **Kind:** bootloader
- **Language:** Rust
- **License:** GPL-3.0-or-later

## What it does

- Boot-entry model (`BootEntry`: id, title, kernel, initrd, options)
- Entry commands: `add`, `list`, `get`, `set-default`, `export`, `path`
- `export` renders a `grub.cfg`-format document (stdout or file)
- State persists under `$XDG_STATE_HOME/sigmaos/`

## CLI

```sh
sigmaos-grub add <id> <title> <kernel> <initrd> <options>
sigmaos-grub list
sigmaos-grub get <id>
sigmaos-grub set-default <id>
sigmaos-grub export [file]    # write grub.cfg (default: stdout)
sigmaos-grub path
```

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Relationship to the shipped boot path

`SigmaOS-ISO` writes real GRUB configs during install (Arch track:
`grub-mkconfig`/custom entries; Debian track: d-i `grub-efi`/`grub-pc`).
This component is the SigmaOS-native config/entry layer — usable for
generating and inspecting boot menus — not yet the installer backend.

## What's next

- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS-boot-manager](https://github.com/AaryanSinghChauhan09/SigmaOS-boot-manager) — systemd-boot/GRUB entry policy + boot counting
- [SigmaOS-ab-boot](https://github.com/AaryanSinghChauhan09/SigmaOS-ab-boot) — A/B slot state machine
- [SigmaOS-sigma-bootloader](https://github.com/AaryanSinghChauhan09/SigmaOS-sigma-bootloader) — modular Rust bootloader
- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) — shipped bootloaders + install paths

## Depends on

- [SigmaOS-system](https://github.com/AaryanSinghChauhan09/SigmaOS-system) — Base system orchestration, process supervision, and resource management

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-grub)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
