// Copyright 2026 CreatorOps Studio
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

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
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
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
pub fn pick_pdf_files_async() -> Receiver<Option<Vec<PathBuf>>> {
    let (tx, rx) = channel::<Option<Vec<PathBuf>>>();
    thread::spawn(move || {
        let future = async {
            rfd::AsyncFileDialog::new()
                .add_filter("PDF files", &["pdf"])
                .add_filter("All files", &["*"])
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
