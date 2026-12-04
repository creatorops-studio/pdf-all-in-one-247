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

//! Structural page operations: merge, split, reorder, delete, extract,
//! duplicate, reverse, rotate (including the Auto-Rotate decision —
//! spec/architecture-spec.md §2.7), insert blank pages, divide pages,
//! N-up layout, booklet imposition, posterize, overlay, combine to
//! single page.
//!
//! Skeleton only. Rotation is applied losslessly by setting the page
//! `/Rotate` entry — page content is never re-encoded (spec §1.2 rule 4).
//! The Auto-Rotate mapping rule is binding: the final `/Rotate` value
//! EQUALS the dominant text angle θ (0→0, 90→90, 180→180, 270→270).
//! The (360−θ) mapping is wrong for 90°/270° and must never be used.
