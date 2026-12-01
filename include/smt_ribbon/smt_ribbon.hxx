/* -*- Mode: C++; tab-width: 4; indent-tabs-mode: nil; c-basic-offset: 4; fill-column: 100 -*- */
/*
 * This file is part of the LibreOffice project.
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */

#pragma once

#include <rtl/ustring.hxx>
#include <sal/types.h>

#include <cstddef>
#include <span>
#include <string_view>

/*
 * C ABI exported by the Rust crate in smt_ribbon/src/lib.rs. The C++ shim links it statically
 * when LibreOffice is configured with --enable-rust-ribbon and falls back to an equivalent C++
 * implementation otherwise.
 */
extern "C"
{
struct SmtRibbonModeEntry
{
    const char* command_arg;
    int has_notebookbar;
};

std::size_t smt_ribbon_resolve_ui_file(const char* app, const char* mode, char* out,
                                       std::size_t out_cap);
int smt_ribbon_should_show(const char* active, const SmtRibbonModeEntry* entries,
                           std::size_t count);
int smt_ribbon_validate_command(const char* command, const char* const* known, std::size_t count);
const char* smt_ribbon_version();
}

namespace smt::ribbon
{
/// One entry of org.openoffice.Office.UI.ToolbarMode/Applications/<app>/Modes
struct ModeEntry
{
    OUString commandArg;
    bool hasNotebookbar;
};

/// UI file to load for the given app and mode; empty when no NotebookBar must be shown.
OUString resolveUiFile(std::u16string_view app, std::u16string_view mode);

/// Whether the NotebookBar must be shown for the active mode.
bool shouldShow(std::u16string_view activeMode, std::span<const ModeEntry> modes);

/// Whether the command is known, with or without the ".uno:" prefix.
bool validateCommand(std::u16string_view command, std::span<const OUString> knownCommands);

/// Version of the engine; "cpp-fallback" when the Rust library was not linked.
OUString version();

} // namespace smt::ribbon

/* vim:set shiftwidth=4 softtabstop=4 expandtab: */
