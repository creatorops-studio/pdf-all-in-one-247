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

//! Tool registry — the single static source of truth for search, browse,
//! and listing (spec/architecture-spec.md §2.2, spec/ui-spec.md §3.7).
//!
//! Prototype scope (spike E): 12 tools — the 6 Most Popular plus the 6
//! task-chip targets and a few more for palette filtering. Every entry
//! carries the fields the UI needs: spec id, display name, category,
//! one-line description, task sentence (plain task language, not a
//! restatement of the tool name), keywords, and min/max input files.
//! All wording is freshly composed for this application.

/// One tool in the registry.
#[derive(Debug, Clone, Copy)]
pub struct Tool {
    /// Stable spec id from `inventory.md` (never reused for another tool).
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// Exactly one of the six categories (ui-spec §2.2).
    pub category: &'static str,
    /// One sentence stating what the tool does.
    pub one_line: &'static str,
    /// Plain-language task sentence ("I want to…").
    pub task_sentence: &'static str,
    /// Short search terms, including formats the tool accepts or produces.
    pub keywords: &'static [&'static str],
    /// Minimum number of input files for a Run to be allowed.
    pub min_files: usize,
    /// Maximum number of input files (`None` = unlimited).
    pub max_files: Option<usize>,
    /// Verb + object label for the primary action button (ui-spec §5.4).
    pub run_label: &'static str,
}

/// All tools known to the prototype, in registry order.
pub static TOOLS: &[Tool] = &[
    Tool {
        id: "T-ORG-01",
        name: "Merge PDF",
        category: "Organize Pages",
        one_line: "Combine several PDFs into one document, in the order you choose.",
        task_sentence: "Combine PDFs into one",
        keywords: &["merge", "combine", "join", "pdf"],
        min_files: 2,
        max_files: None,
        run_label: "Merge PDFs",
    },
    Tool {
        id: "T-CMP-01",
        name: "Compress PDF",
        category: "Optimize & Repair",
        one_line: "Make a PDF smaller so it is easier to send or store.",
        task_sentence: "Make a PDF smaller",
        keywords: &["compress", "shrink", "smaller", "reduce", "size", "pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Compress PDF",
    },
    Tool {
        id: "T-ORG-02",
        name: "Split PDF",
        category: "Organize Pages",
        one_line: "Split one PDF into separate pages or page ranges.",
        task_sentence: "Split a PDF into pages",
        keywords: &["split", "separate", "cut", "extract", "pages", "pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Split PDF",
    },
    Tool {
        id: "T-CFP-07",
        name: "PDF to Word",
        category: "Convert from PDF",
        one_line: "Turn a PDF into an editable Word document.",
        task_sentence: "Turn a PDF into Word",
        keywords: &["pdf", "word", "docx", "doc", "convert"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Convert to Word",
    },
    Tool {
        id: "T-C2P-04",
        name: "JPG to PDF",
        category: "Convert to PDF",
        one_line: "Turn JPG images into a PDF document.",
        task_sentence: "Turn JPG images into a PDF",
        keywords: &["jpg", "jpeg", "image", "photo", "pdf", "convert"],
        min_files: 1,
        max_files: None,
        run_label: "Convert to PDF",
    },
    Tool {
        id: "T-EDT-01",
        name: "Edit PDF",
        category: "Edit & Annotate",
        one_line: "Open a PDF to read it and mark it up.",
        task_sentence: "Edit a PDF",
        keywords: &["edit", "editor", "view", "annotate", "pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Open Editor",
    },
    Tool {
        id: "T-C2P-01",
        name: "Word to PDF",
        category: "Convert to PDF",
        one_line: "Turn a Word document into a PDF.",
        task_sentence: "Turn Word into a PDF",
        keywords: &["word", "docx", "doc", "pdf", "convert"],
        min_files: 1,
        max_files: None,
        run_label: "Convert to PDF",
    },
    Tool {
        id: "T-EDT-07",
        name: "Sign PDF",
        category: "Edit & Annotate",
        one_line: "Add a visible signature to a PDF.",
        task_sentence: "Sign a PDF",
        keywords: &["sign", "signature", "pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Sign PDF",
    },
    Tool {
        id: "T-ORG-09",
        name: "Rotate PDF",
        category: "Organize Pages",
        one_line: "Turn the pages of a PDF to the right way up.",
        task_sentence: "Rotate a PDF",
        keywords: &["rotate", "turn", "orientation", "upside", "pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Rotate PDF",
    },
    Tool {
        id: "T-CFP-01",
        name: "PDF to JPG",
        category: "Convert from PDF",
        one_line: "Turn PDF pages into JPG images.",
        task_sentence: "Turn a PDF into JPG images",
        keywords: &["pdf", "jpg", "jpeg", "image", "convert"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Convert to JPG",
    },
    Tool {
        id: "T-CFP-12",
        name: "PDF to Text",
        category: "Convert from PDF",
        one_line: "Pull the plain text out of a PDF.",
        task_sentence: "Get the text out of a PDF",
        keywords: &["pdf", "text", "txt", "extract", "convert"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Extract Text",
    },
    Tool {
        id: "T-OCR-01",
        name: "OCR PDF",
        category: "Optimize & Repair",
        one_line: "Make scanned pages searchable by recognising their text.",
        task_sentence: "Make a scanned PDF searchable",
        keywords: &["ocr", "scan", "searchable", "recognise", "text", "pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Run OCR",
    },
];

/// The six Most Popular tools, in the fixed order of ui-spec §4.5.
/// The order is fixed across sessions and users.
pub static MOST_POPULAR: &[&str] = &[
    "T-ORG-01", // Merge
    "T-CMP-01", // Compress
    "T-ORG-02", // Split
    "T-CFP-07", // PDF to Word
    "T-C2P-04", // JPG to PDF
    "T-EDT-01", // Edit PDF
];

/// The six "I want to…" task chips (ui-spec §4.3): task language, not tool
/// names. One chip per category, covering the six most common jobs.
/// Each entry is (chip label, tool id it opens).
pub static TASK_CHIPS: &[(&str, &str)] = &[
    ("Combine PDFs into one", "T-ORG-01"),
    ("Make a PDF smaller", "T-CMP-01"),
    ("Turn a PDF into Word", "T-CFP-07"),
    ("Turn Word into a PDF", "T-C2P-01"),
    ("Sign a PDF", "T-EDT-07"),
    ("Split a PDF into pages", "T-ORG-02"),
];

/// The six browse categories, in the order of ui-spec §2.2.
pub static CATEGORIES: &[&str] = &[
    "Organize Pages",
    "Convert to PDF",
    "Convert from PDF",
    "Edit & Annotate",
    "Optimize & Repair",
    "Secure & Share",
];

/// Look a tool up by spec id.
pub fn tool_by_id(id: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.id == id)
}

/// Case-insensitive search over name, task sentence, one-line
/// description, and keywords, ranked by the tiers of ui-spec §3.3
/// (highest to lowest): exact/prefix name match, name-substring match,
/// keyword/synonym match, task-phrase match, description match. Within
/// a tier, registry order wins. Returns at most `max` results. An empty
/// query returns the Most Popular six (ui-spec §3.6: the palette is a
/// useful launcher with an empty query too).
///
/// NOTE: fuzzy tolerance (one typo, §3.4) is NOT implemented in this
/// prototype — only exact substring matches count. Recorded as a gap.
pub fn search_tools(query: &str, max: usize) -> Vec<&'static Tool> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return MOST_POPULAR
            .iter()
            .filter_map(|id| tool_by_id(id))
            .take(max)
            .collect();
    }
    let mut scored: Vec<(u8, &Tool)> = TOOLS
        .iter()
        .filter_map(|t| {
            let name = t.name.to_lowercase();
            let score = if name.starts_with(&query) {
                0
            } else if name.contains(&query) {
                1
            } else if t.keywords.iter().any(|k| k.contains(query.as_str())) {
                2
            } else if t.task_sentence.to_lowercase().contains(&query) {
                3
            } else if t.one_line.to_lowercase().contains(&query) {
                4
            } else {
                return None;
            };
            Some((score, t))
        })
        .collect();
    // Stable sort: ties keep registry order.
    scored.sort_by_key(|(score, _)| *score);
    scored.into_iter().map(|(_, t)| t).take(max).collect()
}
