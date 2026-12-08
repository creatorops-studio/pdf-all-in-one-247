// Copyright (c) 2026 CreatorOps Studio
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

//! Child-process spawning helpers (M15, boss point 2: no console window).
//!
//! The app itself is a GUI app on Windows (`windows_subsystem =
//! "windows"` in `crates/app/src/main.rs`, PE subsystem 2), but every
//! `tesseract.exe` the engine spawns is a *console*-subsystem binary:
//! when a GUI parent spawns one without `CREATE_NO_WINDOW`, Windows
//! creates a visible console window for the child — the "cmd window
//! pops up" the boss reported on the real machine (preflight on
//! opening Rotate, one spawn per scanned page in Auto-Rotate, one per
//! page in OCR). Every tesseract spawn in this crate goes through
//! [`no_window`] so no console window can appear. On other platforms
//! it is a no-op.

use std::process::Command;

/// Hide the console window of a child process on Windows
/// (`CREATE_NO_WINDOW`, 0x08000000). No-op elsewhere.
pub fn no_window(cmd: &mut Command) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = cmd;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The helper must not break spawning: a trivial child still runs
    /// and exits 0 with the flag applied.
    #[test]
    fn no_window_command_still_runs() {
        let mut cmd = if cfg!(target_os = "windows") {
            let mut c = Command::new("cmd");
            c.args(["/C", "echo", "hi"]);
            c
        } else {
            Command::new("true")
        };
        no_window(&mut cmd);
        let output = cmd.output().expect("child must spawn");
        assert!(output.status.success());
    }
}
