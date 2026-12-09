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

//! Native file dialogs via `rfd` 0.17 (spec/architecture-spec.md §2.1, §3.1).
//!
//! The async API is used (`AsyncFileDialog::pick_files`), driven on a
//! worker thread by a tiny hand-rolled `block_on` (park/unpark waker),
//! so no async runtime dependency is needed and the dialog never blocks
//! the egui event loop. Results come back to the UI through a channel.
//!
//! NOTE (spike E): the dialog itself could not be exercised interactively
//! on this headless VM (no user to click it, and no zenity/kdialog helper
//! is installed). The wiring — spawn thread, open dialog, send paths —
//! compiles and is exercised only up to the spawn. Interactive behaviour
//! on Windows (the target platform) still needs a manual check.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::task::{Context, Poll, Wake, Waker};
use std::thread;

/// Minimal single-threaded executor: park the worker thread until the
/// future's waker fires, then poll again. Only used on the dialog worker
/// thread, never on the UI thread.
fn block_on<F: Future>(future: F) -> F::Output {
    struct ThreadWaker(thread::Thread);
    impl Wake for ThreadWaker {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
        fn wake_by_ref(self: &Arc<Self>) {
            self.0.unpark();
        }
    }

    let mut future = Box::pin(future);
    let waker = Waker::from(Arc::new(ThreadWaker(thread::current())));
    let mut cx = Context::from_waker(&waker);
    loop {
        match future.as_mut().poll(&mut cx) {
            Poll::Ready(value) => return value,
            Poll::Pending => thread::park(),
        }
    }
}

/// Open the native multi-file picker on a worker thread and return a
/// receiver for the result: `Some(paths)` when files were chosen,
/// `None` when the user cancelled the dialog. The returned `Pin<Box<...>>`
/// dance is avoided by keeping the future on the worker thread only.
/// Filter labels are English; use [`pick_files_async_in`] for a
/// localised picker with a filter matching the tool.
pub fn pick_pdf_files_async() -> Receiver<Option<Vec<PathBuf>>> {
    pick_pdf_files_async_in(crate::i18n::Language::English)
}

/// Open the native multi-file picker with filter labels in `lang`
/// (M11f): ("PDF files", "All files") localised. Same hand-rolled
/// `block_on` pattern and result shape as [`pick_pdf_files_async`].
/// Kept for PDF tools; other tools go through
/// [`pick_files_async_in`] so the first filter matches what the tool
/// accepts.
pub fn pick_pdf_files_async_in(lang: crate::i18n::Language) -> Receiver<Option<Vec<PathBuf>>> {
    pick_files_async_in(lang, vec!["pdf"])
}

/// Open the native multi-file picker on a worker thread with filter
/// labels in `lang` and a first filter matching `extensions` (M12
/// fix): image tools show an "Image files" filter, Word tools a
/// "Word documents" filter, instead of the old hardcoded "PDF files"
/// filter for every tool. The second filter is always "All files".
/// Same hand-rolled `block_on` pattern and result shape as
/// [`pick_pdf_files_async_in`].
///
/// NOTE: the dialog itself still cannot be exercised headlessly
/// (spike E note at the top of this file); the label choice is
/// unit-tested in `i18n` (`dialog_filter_labels_for`).
pub fn pick_files_async_in(
    lang: crate::i18n::Language,
    extensions: Vec<&'static str>,
) -> Receiver<Option<Vec<PathBuf>>> {
    let (tx, rx) = channel::<Option<Vec<PathBuf>>>();
    let (primary_label, all_label) =
        crate::i18n::dialog_filter_labels_for(lang, &extensions);
    thread::spawn(move || {
        let future = async {
            rfd::AsyncFileDialog::new()
                .add_filter(primary_label, &extensions)
                .add_filter(all_label, &["*"])
                .pick_files()
                .await
        };
        // `pick_files` returns `Option<Vec<FileHandle>>`; keep the future
        // type concrete by awaiting it inside this async block.
        let result: Option<Vec<PathBuf>> = block_on(future).map(|handles| {
            handles
                .iter()
                .map(|h| h.path().to_path_buf())
                .collect::<Vec<PathBuf>>()
        });
        let _ = tx.send(result);
    });
    rx
}

/// Open the native single-image picker on a worker thread and
/// return a receiver for the result: `Some(path)` when an image
/// was chosen, `None` when the user cancelled the dialog. Used by
/// the Watermark panel (T-EDT-04, M19) to pick the stamp image.
/// Same hand-rolled `block_on` pattern as [`pick_files_async_in`].
pub fn pick_image_file_async() -> Receiver<Option<PathBuf>> {    let (tx, rx) = channel::<Option<PathBuf>>();
    thread::spawn(move || {
        let future = async {
            rfd::AsyncFileDialog::new()
                .add_filter(
                    "Image files",
                    &["png", "jpg", "jpeg", "webp", "bmp", "tiff", "gif"],
                )
                .add_filter("All files", &["*"])
                .pick_file()
                .await
        };
        let result: Option<PathBuf> = block_on(future).map(|h| h.path().to_path_buf());
        let _ = tx.send(result);
    });
    rx
}

/// Open the native single-certificate picker on a worker thread
/// and return a receiver for the result: `Some(path)` when a
/// certificate was chosen, `None` when the user cancelled the
/// dialog. Used by the Digital Signature panel (T-SEC-08, M22) to
/// pick the user's own .pfx / .p12 / .pem file. Same hand-rolled
/// `block_on` pattern as [`pick_files_async_in`].
pub fn pick_cert_file_async() -> Receiver<Option<PathBuf>> {
    let (tx, rx) = channel::<Option<PathBuf>>();
    thread::spawn(move || {
        let future = async {
            rfd::AsyncFileDialog::new()
                .add_filter("Certificate files", &["pfx", "p12", "pem"])
                .add_filter("All files", &["*"])
                .pick_file()
                .await
        };
        let result: Option<PathBuf> = block_on(future).map(|h| h.path().to_path_buf());
        let _ = tx.send(result);
    });
    rx
}

/// Open the native folder picker on a worker thread and return a
/// receiver for the result: `Some(folder)` when a folder was chosen,
/// `None` when the user cancelled the dialog. Same hand-rolled
/// `block_on` pattern as [`pick_pdf_files_async`].
pub fn pick_folder_async() -> Receiver<Option<PathBuf>> {
    let (tx, rx) = channel::<Option<PathBuf>>();
    thread::spawn(move || {
        let future = async { rfd::AsyncFileDialog::new().pick_folder().await };
        let result: Option<PathBuf> = block_on(future).map(|h| h.path().to_path_buf());
        let _ = tx.send(result);
    });
    rx
}

/// Open the native save dialog on a worker thread, pre-filled with
/// `default_name`, and return a receiver for the result: `Some(path)`
/// when the user picked a destination, `None` when they cancelled.
/// The caller copies the output file there; the original is not moved.
pub fn save_file_async(default_name: &str) -> Receiver<Option<PathBuf>> {
    let default_name = default_name.to_string();
    let (tx, rx) = channel::<Option<PathBuf>>();
    thread::spawn(move || {
        let future = async {
            rfd::AsyncFileDialog::new()
                .set_file_name(default_name)
                .save_file()
                .await
        };
        let result: Option<PathBuf> = block_on(future).map(|h| h.path().to_path_buf());
        let _ = tx.send(result);
    });
    rx
}

/// Open a file with the operating system's default application.
///
/// PROVISIONAL (M7): the in-app viewer is not built yet, so "Open"
/// hands the output to the OS default app. The mapping is:
/// Windows `cmd /C start "" <path>`, macOS `open <path>`,
/// Linux `xdg-open <path>`. Spawning the helper is enough — the
/// caller reports a spawn failure as a plain notice, never a crash.
pub fn open_with_default(path: &Path) -> std::io::Result<()> {
    let path_str = path.to_string_lossy().to_string();
    #[cfg(target_os = "windows")]
    {
        // M15: `cmd /C start` spawns a console window of its own —
        // hide it (CREATE_NO_WINDOW); the target app still opens.
        use std::os::windows::process::CommandExt;
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &path_str])
            .creation_flags(0x0800_0000)
            .spawn()?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(&path_str).spawn()?;
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(&path_str)
            .spawn()?;
    }
    Ok(())
}

/// Build the single Explorer `/select` argument for `path`.
///
/// The path is wrapped in double quotes and the whole token is passed
/// to Explorer as ONE raw argument (see [`show_in_folder`]): quoting
/// only the path keeps the `/select` switch itself unquoted, which is
/// what Explorer needs to recognise it. A path with spaces — e.g. the
/// ` (2)` suffix added on an output-name collision — would otherwise
/// make Rust quote the entire `/select,<path>` token and Explorer
/// would open the folder without selecting the file. Windows forbids
/// `"` in file names, so no further escaping is needed.
///
/// Compiled on Windows and in tests, so it is unit-testable on
/// every platform; only the Windows branch of [`show_in_folder`]
/// uses it at runtime.
#[cfg(any(target_os = "windows", test))]
fn select_arg(path: &Path) -> String {
    format!("/select,\"{}\"", path.display())
}

/// Open the folder containing `path`, with the file selected where
/// the platform supports it.
///
/// Windows `explorer /select,"<path>"` (passed via `raw_arg` so Rust
/// does not re-quote the token — see [`select_arg`]), macOS
/// `open <folder>`, Linux `xdg-open <folder>` (selection is not
/// supported there, so the folder itself opens). A path with no
/// parent folder is an error.
pub fn show_in_folder(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt; // raw_arg, stable since Rust 1.62.0
        std::process::Command::new("explorer")
            .raw_arg(select_arg(path))
            .spawn()?;
    }
    #[cfg(target_os = "macos")]
    {
        let Some(parent) = path.parent() else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "path has no parent folder",
            ));
        };
        std::process::Command::new("open")
            .arg(parent.to_string_lossy().to_string())
            .spawn()?;
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let Some(parent) = path.parent() else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "path has no parent folder",
            ));
        };
        std::process::Command::new("xdg-open")
            .arg(parent.to_string_lossy().to_string())
            .spawn()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_arg_quotes_path_with_spaces() {
        // The ` (2)` collision suffix (M11a): the switch itself must
        // stay unquoted and only the path is quoted, so Explorer
        // still recognises /select.
        assert_eq!(
            select_arg(Path::new(
                r"E:\Downloads\Scan\img-Z03155617-rotated (2).pdf"
            )),
            r#"/select,"E:\Downloads\Scan\img-Z03155617-rotated (2).pdf""#
        );
    }

    #[test]
    fn select_arg_quotes_plain_path_too() {
        // A path without spaces gets the same shape; Explorer accepts
        // the quoted path either way.
        assert_eq!(
            select_arg(Path::new(r"E:\Downloads\Scan\img-Z03155617-rotated.pdf")),
            r#"/select,"E:\Downloads\Scan\img-Z03155617-rotated.pdf""#
        );
    }

    #[test]
    fn select_arg_quotes_output_dir_with_spaces() {
        // M11 verification: the output DIRECTORY itself contains
        // spaces, so the path is quoted as a whole — the `/select`
        // switch stays outside the quotes in both the first run and
        // the ` (2)` collision run.
        assert_eq!(
            select_arg(Path::new(r"E:\My Scans\Test Output\img-rotated.pdf")),
            r#"/select,"E:\My Scans\Test Output\img-rotated.pdf""#
        );
        assert_eq!(
            select_arg(Path::new(
                r"E:\My Scans\Test Output\img-rotated (2).pdf"
            )),
            r#"/select,"E:\My Scans\Test Output\img-rotated (2).pdf""#
        );
    }

    #[test]
    fn select_arg_quotes_filename_with_spaces_from_first_run() {
        // A file name with spaces from the very first run (no
        // collision suffix needed): same shape, switch unquoted,
        // only the path quoted.
        assert_eq!(
            select_arg(Path::new(r"E:\Downloads\My File.pdf")),
            r#"/select,"E:\Downloads\My File.pdf""#
        );
    }
}
