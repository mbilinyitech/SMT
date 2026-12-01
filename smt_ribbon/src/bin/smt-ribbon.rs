/* -*- Mode: rust; tab-width: 4; indent-tabs-mode: nil; c-basic-offset: 4; fill-column: 100 -*- */
/*
 * This file is part of the LibreOffice project.
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */

//! `smt-ribbon` — command line front end of the ribbon engine.
//!
//! ```text
//! smt-ribbon version
//! smt-ribbon resolve <app> <mode>
//! smt-ribbon show <active-mode> <command-arg>=<0|1>[,<command-arg>=<0|1>...]
//! smt-ribbon scan <file.ui>
//! smt-ribbon validate <file.ui> <known-commands.txt>
//! ```

use std::process::ExitCode;

use smt_ribbon::{
    resolve_ui_file, scan_commands, should_show, validate_command, ModeEntry, VERSION,
};

fn usage() -> ExitCode {
    eprintln!(
        "usage:\n  \
         smt-ribbon version\n  \
         smt-ribbon resolve <app> <mode>\n  \
         smt-ribbon show <active-mode> <command-arg>=<0|1>[,...]\n  \
         smt-ribbon scan <file.ui>\n  \
         smt-ribbon validate <file.ui> <known-commands.txt>"
    );
    ExitCode::from(2)
}

fn parse_modes(value: &str) -> Vec<ModeEntry<'_>> {
    value
        .split(',')
        .filter_map(|item| {
            let (command_arg, has) = item.split_once('=')?;
            Some(ModeEntry { command_arg, has_notebookbar: has.trim() == "1" })
        })
        .collect()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first().map(String::as_str) else {
        return usage();
    };

    match (command, args.len()) {
        ("version", 1) => {
            println!("smt-ribbon {VERSION}");
            ExitCode::SUCCESS
        }

        ("resolve", 3) => {
            match resolve_ui_file(&args[1], &args[2]) {
                Some(ui_file) => {
                    println!("{ui_file}");
                    ExitCode::SUCCESS
                }
                None => {
                    println!("(none)");
                    ExitCode::from(1)
                }
            }
        }

        ("show", 3) => {
            let entries = parse_modes(&args[2]);
            let show = should_show(&args[1], &entries);
            println!("{}", if show { "show" } else { "hide" });
            ExitCode::from(u8::from(!show))
        }

        ("scan", 2) => match std::fs::read_to_string(&args[1]) {
            Ok(xml) => {
                for command in scan_commands(&xml) {
                    println!("{command}");
                }
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("smt-ribbon: {}: {error}", args[1]);
                ExitCode::from(2)
            }
        },

        ("validate", 3) => {
            let (ui_file, known_file) = (&args[1], &args[2]);
            let (Ok(xml), Ok(known)) = (
                std::fs::read_to_string(ui_file),
                std::fs::read_to_string(known_file),
            ) else {
                eprintln!("smt-ribbon: cannot read {ui_file} or {known_file}");
                return ExitCode::from(2);
            };

            let known: Vec<&str> = known
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .collect();

            let commands = scan_commands(&xml);
            let mut unresolved = 0;
            for command in &commands {
                if !validate_command(command, &known) {
                    println!("UNRESOLVED {command}");
                    unresolved += 1;
                }
            }

            println!(
                "{}: {} commands, {} unresolved",
                ui_file,
                commands.len(),
                unresolved
            );
            ExitCode::from(u8::from(unresolved > 0))
        }

        _ => usage(),
    }
}
