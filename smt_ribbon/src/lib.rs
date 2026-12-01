/* -*- Mode: rust; tab-width: 4; indent-tabs-mode: nil; c-basic-offset: 4; fill-column: 100 -*- */
/*
 * This file is part of the LibreOffice project.
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */

//! Ribbon (NotebookBar) decision engine.
//!
//! The crate is deliberately dependency free: it is compiled from inside the LibreOffice gbuild
//! tree, where pulling crates from the network during a build is not acceptable.
//!
//! All the decisions that used to be spread over `SfxNotebookBar.cxx` and the Base controller live
//! here, so the C++ side only marshals strings and talks to UNO/VCL.

use std::ffi::{c_char, c_int, CStr};

/// Mode that disables the NotebookBar and keeps the classic toolbars.
pub const DEFAULT_MODE: &str = "Default";

/// Prefix shared by every NotebookBar UI file name.
pub const UI_FILE_PREFIX: &str = "notebookbar";

/// Suffix shared by every NotebookBar UI file name.
pub const UI_FILE_SUFFIX: &str = ".ui";

/// Mode that selects a single classic toolbar instead of a ribbon.
pub const SINGLE_MODE: &str = "Single";

/// One entry of `org.openoffice.Office.UI.ToolbarMode/Applications/<app>/Modes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeEntry<'a> {
    /// Value of the `CommandArg` property, e.g. `notebookbar.ui`.
    pub command_arg: &'a str,
    /// Value of the `HasNotebookbar` property.
    pub has_notebookbar: bool,
}

fn sanitize(value: &str) -> &str {
    value.trim()
}

/// True when `mode` names a NotebookBar UI file, e.g. `notebookbar.ui` or
/// `notebookbar_compact.ui`. Rejects anything that could escape the module UI directory.
pub fn is_ui_file_name(mode: &str) -> bool {
    let mode = sanitize(mode);
    mode.len() >= UI_FILE_PREFIX.len() + UI_FILE_SUFFIX.len()
        && mode.starts_with(UI_FILE_PREFIX)
        && mode.ends_with(UI_FILE_SUFFIX)
        && !mode.contains(['/', '\\', ':'])
        && !mode.contains("..")
}

/// Resolves the UI file to load for `app` when `mode` is selected.
///
/// `None` means "no NotebookBar": the classic toolbars stay in place.
pub fn resolve_ui_file<'a>(app: &str, mode: &'a str) -> Option<&'a str> {
    if sanitize(app).is_empty() {
        return None;
    }

    let mode = sanitize(mode);
    if mode.is_empty() || mode.eq_ignore_ascii_case(DEFAULT_MODE) {
        return None;
    }
    if mode.eq_ignore_ascii_case(SINGLE_MODE) {
        return None;
    }

    if is_ui_file_name(mode) {
        Some(mode)
    } else {
        None
    }
}

/// Mirrors the `HasNotebookbar` lookup for the active mode.
///
/// An unknown or empty active mode means "no NotebookBar", which is what the C++ code did when the
/// `Modes` node could not be read.
pub fn should_show(active: &str, entries: &[ModeEntry<'_>]) -> bool {
    let active = sanitize(active);
    if active.is_empty() {
        return false;
    }

    entries
        .iter()
        .find(|entry| sanitize(entry.command_arg) == active)
        .map(|entry| entry.has_notebookbar)
        .unwrap_or(false)
}

/// Strips the optional `.uno:` prefix and surrounding whitespace from a command name.
pub fn normalize_command(command: &str) -> &str {
    let command = command.trim();
    command.strip_prefix(".uno:").unwrap_or(command)
}

/// True when `command` is one of `known` (with or without the `.uno:` prefix).
pub fn validate_command(command: &str, known: &[&str]) -> bool {
    let command = normalize_command(command);
    !command.is_empty() && known.iter().any(|known| normalize_command(known) == command)
}

/// Collects the `.uno:` commands referenced by a NotebookBar `.ui` file.
///
/// This is a plain text scan on purpose: the CLI has to run before LibreOffice is built, so no XML
/// parser is available and no dependency may be added.
pub fn scan_commands(xml: &str) -> Vec<String> {
    const NEEDLE: &str = "action-name";
    const PREFIX: &str = ".uno:";

    let mut commands: Vec<String> = Vec::new();
    let mut rest = xml;

    while let Some(start) = rest.find(NEEDLE) {
        // every iteration consumes one occurrence, so the loop always makes progress
        rest = &rest[start + NEEDLE.len()..];
        // `name="action-name"` ends with a quote before the value starts
        let trimmed = rest.trim_start();
        let trimmed = trimmed.strip_prefix('"').unwrap_or(trimmed).trim_start();

        let value = if let Some(after_equals) = trimmed.strip_prefix('=') {
            // attribute form: action-name=".uno:Undo"
            let after_equals = after_equals.trim_start();
            let Some(after_quote) = after_equals.strip_prefix('"') else { continue };
            match after_quote.find('"') {
                Some(end) => &after_quote[..end],
                None => continue,
            }
        } else if let Some(after_tag) = trimmed.strip_prefix('>') {
            // element form: <property name="action-name">.uno:Undo</property>
            match after_tag.find('<') {
                Some(end) => &after_tag[..end],
                None => continue,
            }
        } else {
            continue;
        };

        let Some(command) = value.trim().strip_prefix(PREFIX) else { continue };
        if !command.is_empty() && !commands.iter().any(|known| known == command) {
            commands.push(command.to_string());
        }
    }

    commands.sort();
    commands
}

/// Version of the engine, reported by `smt-ribbon version` and by the extension.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

// ---------------------------------------------------------------------------------------------
// C ABI used by the LibreOffice C++ shim (include/smt_ribbon/smt_ribbon.hxx)
// ---------------------------------------------------------------------------------------------

/// One `Modes` entry as seen by C++.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SmtModeEntry {
    pub command_arg: *const c_char,
    pub has_notebookbar: c_int,
}

/// # Safety
/// `value` must be null or a NUL terminated string.
unsafe fn as_str<'a>(value: *const c_char) -> Option<&'a str> {
    if value.is_null() {
        return None;
    }
    CStr::from_ptr(value).to_str().ok()
}

/// # Safety
/// `out` must be writable for `out_cap` bytes.
unsafe fn write_out(value: &str, out: *mut c_char, out_cap: usize) -> usize {
    if out.is_null() || out_cap == 0 {
        return 0;
    }

    let bytes = value.as_bytes();
    if bytes.len() + 1 > out_cap {
        return 0;
    }

    std::ptr::copy_nonoverlapping(bytes.as_ptr(), out.cast::<u8>(), bytes.len());
    *out.add(bytes.len()) = 0;
    bytes.len()
}

/// Writes the UI file to load for `app`/`mode` into `out`.
///
/// Returns the length written, or 0 when no NotebookBar must be shown (or the buffer is too small).
///
/// # Safety
/// `app` and `mode` must be NUL terminated strings or null; `out` must be writable for `out_cap`
/// bytes.
#[no_mangle]
pub unsafe extern "C" fn smt_ribbon_resolve_ui_file(
    app: *const c_char,
    mode: *const c_char,
    out: *mut c_char,
    out_cap: usize,
) -> usize {
    let Some(app) = as_str(app) else { return 0 };
    let Some(mode) = as_str(mode) else { return 0 };

    match resolve_ui_file(app, mode) {
        Some(ui_file) => write_out(ui_file, out, out_cap),
        None => 0,
    }
}

/// Returns 1 when the NotebookBar must be shown for `active` given the `Modes` table, else 0.
///
/// # Safety
/// `active` must be a NUL terminated string or null; `entries` must point to `count` entries.
#[no_mangle]
pub unsafe extern "C" fn smt_ribbon_should_show(
    active: *const c_char,
    entries: *const SmtModeEntry,
    count: usize,
) -> c_int {
    let Some(active) = as_str(active) else { return 0 };
    if entries.is_null() || count == 0 {
        return 0;
    }

    let entries = std::slice::from_raw_parts(entries, count);
    let parsed: Vec<ModeEntry<'_>> = entries
        .iter()
        .filter_map(|entry| {
            let command_arg = as_str(entry.command_arg)?;
            Some(ModeEntry {
                command_arg,
                has_notebookbar: entry.has_notebookbar != 0,
            })
        })
        .collect();

    c_int::from(should_show(active, &parsed))
}

/// Returns 1 when `command` is part of `known`, else 0.
///
/// # Safety
/// `command` must be a NUL terminated string or null; `known` must point to `count` strings.
#[no_mangle]
pub unsafe extern "C" fn smt_ribbon_validate_command(
    command: *const c_char,
    known: *const *const c_char,
    count: usize,
) -> c_int {
    let Some(command) = as_str(command) else { return 0 };
    if known.is_null() || count == 0 {
        return 0;
    }

    let known = std::slice::from_raw_parts(known, count);
    let parsed: Vec<&str> = known.iter().filter_map(|entry| as_str(*entry)).collect();

    c_int::from(validate_command(command, &parsed))
}

/// Returns the engine version as a static NUL terminated string.
#[no_mangle]
pub extern "C" fn smt_ribbon_version() -> *const c_char {
    // SAFETY: the literal is NUL terminated and has a static lifetime.
    c"0.1.0".as_ptr()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    #[test]
    fn ui_file_names_are_recognized() {
        assert!(is_ui_file_name("notebookbar.ui"));
        assert!(is_ui_file_name("notebookbar_compact.ui"));
        assert!(is_ui_file_name("notebookbar_groupedbar_full.ui"));
        assert!(!is_ui_file_name("Default"));
        assert!(!is_ui_file_name(""));
        assert!(!is_ui_file_name("../notebookbar.ui"));
        assert!(!is_ui_file_name("notebookbar.ui/../../x"));
        assert!(!is_ui_file_name("notebookbar"));
    }

    #[test]
    fn default_mode_means_no_ribbon() {
        assert_eq!(resolve_ui_file("Base", "Default"), None);
        assert_eq!(resolve_ui_file("Base", ""), None);
        assert_eq!(resolve_ui_file("Base", "default"), None);
        assert_eq!(resolve_ui_file("Base", "Single"), None);
    }

    #[test]
    fn tabbed_modes_resolve_to_their_ui_file() {
        assert_eq!(resolve_ui_file("Base", "notebookbar.ui"), Some("notebookbar.ui"));
        assert_eq!(
            resolve_ui_file("Base", " notebookbar_compact.ui "),
            Some("notebookbar_compact.ui")
        );
        assert_eq!(resolve_ui_file("Base", "SomethingElse"), None);
        assert_eq!(resolve_ui_file("", "notebookbar.ui"), None);
    }

    #[test]
    fn should_show_follows_has_notebookbar() {
        let entries = [
            ModeEntry { command_arg: "Default", has_notebookbar: false },
            ModeEntry { command_arg: "notebookbar.ui", has_notebookbar: true },
            ModeEntry { command_arg: "notebookbar_compact.ui", has_notebookbar: true },
            ModeEntry { command_arg: "Single", has_notebookbar: false },
        ];

        assert!(should_show("notebookbar.ui", &entries));
        assert!(should_show("notebookbar_compact.ui", &entries));
        assert!(!should_show("Default", &entries));
        assert!(!should_show("Single", &entries));
        assert!(!should_show("unknown.ui", &entries));
        assert!(!should_show("", &entries));
        assert!(!should_show("notebookbar.ui", &[]));
    }

    #[test]
    fn commands_are_normalized() {
        assert_eq!(normalize_command(" .uno:Undo "), "Undo");
        assert_eq!(normalize_command("Undo"), "Undo");
        assert!(validate_command(".uno:Undo", &["Undo", "Redo"]));
        assert!(validate_command("Undo", &[".uno:Undo"]));
        assert!(!validate_command("Nope", &["Undo"]));
        assert!(!validate_command("", &["Undo"]));
    }

    #[test]
    fn scan_finds_commands_once() {
        let xml = r#"
            <object class="GtkToolButton" id="btnUndo">
              <property name="action-name">.uno:Undo</property>
            </object>
            <property name="action-name">.uno:Redo</property>
            <property name="action-name">.uno:Undo</property>
            <property name="action-name">not-a-command</property>
        "#;

        assert_eq!(scan_commands(xml), vec!["Redo".to_string(), "Undo".to_string()]);
        assert!(scan_commands("").is_empty());
    }

    #[test]
    fn ffi_round_trip() {
        let app = CString::new("Base").unwrap();
        let mode = CString::new("notebookbar_compact.ui").unwrap();
        let mut buffer = [0 as c_char; 64];

        let len = unsafe {
            smt_ribbon_resolve_ui_file(app.as_ptr(), mode.as_ptr(), buffer.as_mut_ptr(), buffer.len())
        };
        assert_eq!(len, "notebookbar_compact.ui".len());
        let written = unsafe { CStr::from_ptr(buffer.as_ptr()) }.to_str().unwrap();
        assert_eq!(written, "notebookbar_compact.ui");

        // a too small buffer reports 0 instead of truncating
        let small =
            unsafe { smt_ribbon_resolve_ui_file(app.as_ptr(), mode.as_ptr(), buffer.as_mut_ptr(), 4) };
        assert_eq!(small, 0);

        let active = CString::new("notebookbar.ui").unwrap();
        let arg = CString::new("notebookbar.ui").unwrap();
        let entries = [SmtModeEntry { command_arg: arg.as_ptr(), has_notebookbar: 1 }];
        assert_eq!(
            unsafe { smt_ribbon_should_show(active.as_ptr(), entries.as_ptr(), entries.len()) },
            1
        );

        let undo = CString::new(".uno:Undo").unwrap();
        let known = [CString::new("Undo").unwrap()];
        let known_ptrs: Vec<*const c_char> = known.iter().map(|entry| entry.as_ptr()).collect();
        assert_eq!(
            unsafe { smt_ribbon_validate_command(undo.as_ptr(), known_ptrs.as_ptr(), known_ptrs.len()) },
            1
        );
    }
}
