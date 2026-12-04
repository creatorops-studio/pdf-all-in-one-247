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

//! PDF All in One 247 — application library.
//!
//! Layer 1 (UI shell, egui/eframe) + Layer 2 (tool orchestration).
//! The binary in `main.rs` is a thin entry point; the shell lives here
//! so the `egui_kittest` integration tests can drive the real app.

pub mod app;
pub mod dialogs;
pub mod i18n;
pub mod job;
pub mod registry;
pub mod storage;
