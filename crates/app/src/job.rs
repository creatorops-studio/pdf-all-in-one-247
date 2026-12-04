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

//! Job runner — the async-job pattern (spec/architecture-spec.md §2.1–§2.2).
//!
//! A long job never blocks the interface: the job runs on a worker thread,
//! reports progress through a channel, and the UI repaints on progress.
//! The user can cancel a running job from every tool screen.
//!
//! PROTOTYPE: the worker simulates real work (a loop with sleeps) and does
//! NOT call any PDF engine yet. The UI never touches PDF bytes (§2.6).
//! The channel/repaint/cancel shape is the real one; the work inside the
//! loop is fake and will be replaced by a real orchestration call.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Messages the worker thread sends to the UI thread.
#[derive(Debug)]
pub enum JobMsg {
    /// Progress as a fraction 0.0–1.0.
    Progress(f32),
    /// The job finished. The output name/size are fake in the prototype
    /// (no PDF was written); the shape is what the real runner returns.
    Done {
        output_name: String,
        output_size: u64,
    },
    /// The job was cancelled and stopped cleanly.
    Cancelled,
}

/// A running job: its progress channel, its cancel flag, and its thread.
pub struct JobHandle {
    /// The UI polls this every frame (non-blocking `try_recv`).
    pub rx: Receiver<JobMsg>,
    /// Setting this to `true` asks the worker to stop at the next step.
    pub cancel: Arc<AtomicBool>,
    /// Held so the thread is joined (detached on drop is not used: the
    /// worker always exits promptly after cancel or completion).
    _thread: JoinHandle<()>,
}

/// Start a FAKE long job on a worker thread.
///
/// `tool_id` and `output_name` are only used to label the result.
/// The worker runs 100 steps of ~25 ms each (≈2.5 s), checks the cancel
/// flag at every step, and sends `Progress` after each step.
pub fn start_fake_job(tool_id: &str, output_name: String, output_size: u64) -> JobHandle {
    let (tx, rx) = channel::<JobMsg>();
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_worker = Arc::clone(&cancel);
    let tool_id = tool_id.to_string();
    let thread = thread::spawn(move || {
        let steps = 100u32;
        for step in 1..=steps {
            if cancel_worker.load(Ordering::SeqCst) {
                let _ = tx.send(JobMsg::Cancelled);
                return;
            }
            thread::sleep(Duration::from_millis(25));
            if cancel_worker.load(Ordering::SeqCst) {
                let _ = tx.send(JobMsg::Cancelled);
                return;
            }
            let _ = tx.send(JobMsg::Progress(step as f32 / steps as f32));
        }
        let _ = tx.send(JobMsg::Done {
            output_name,
            output_size,
        });
        let _ = tool_id;
    });
    JobHandle {
        rx,
        cancel,
        _thread: thread,
    }
}
