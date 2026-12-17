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

//! Tool registry — the single static source of truth for search, browse,
//! and listing (spec/architecture-spec.md §2.2, spec/ui-spec.md §3.7).
//!
//! Scope (M7): 22 tools — the 12 prototype tools plus the 10 missing
//! MVP entries — plus the 6 M19 tools (T-EDT-04, T-ORG-25, T-ORG-06,
//! T-ORG-05, T-EDT-03, T-EDT-06) and the 8 M20 tools (T-CFP-07 and
//! T-C2P-01 become implemented; T-CFP-08, T-CFP-16, T-C2P-02,
//! T-C2P-03, T-CMP-08, T-C2P-34 are new), the 2 M22 tools (T-SEC-08,
//! T-SEC-09), the 5 M23 target-size variants (T-CMP-02..06), and the
//! M24 Compress for Email variant (T-CMP-07, target 10 MB), 49 in
//! total. Every entry carries the fields the UI needs: spec id,
//! display name, category (verified against ui-spec §2.7), one-line
//! description, task sentence (plain task language, not a restatement
//! of the tool name), keywords, synonyms, input/output file types, and
//! min/max input files. All wording is freshly composed for this
//! application. Keywords and synonyms include the common Vietnamese
//! words a Vietnamese-speaking user would type for each job; they are
//! search keys and work while the UI language is English (ui-spec
//! §3.7).
//!
//! Search (ui-spec §3.3–§3.5): diacritic-insensitive, one-typo
//! tolerant (Damerau-Levenshtein distance <= 1 per query word), ranked
//! by tier — exact/prefix name (0), name substring (1),
//! keyword/synonym/format (2), task phrase (3), description (4) —
//! with fuzzy matches ranked strictly below every exact tier. On an
//! equal text-match tier, favourites rank above used tools, which rank
//! above unused ones; boosting never hides a better text match.

use crate::i18n::{self, Language};

/// One tool in the registry.
#[derive(Debug, Clone, Copy)]
pub struct Tool {
    /// Stable spec id from `inventory.md` (never reused for another tool).
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// Exactly one of the six categories (ui-spec §2.2, §2.7).
    pub category: &'static str,
    /// One sentence stating what the tool does.
    pub one_line: &'static str,
    /// Plain-language task sentence ("I want to…").
    pub task_sentence: &'static str,
    /// Short search terms, including formats the tool accepts or produces.
    pub keywords: &'static [&'static str],
    /// Alternative words a user might type instead of the tool name.
    /// Every tool has at least 3 (ui-spec §3.7).
    pub synonyms: &'static [&'static str],
    /// File types (extensions, no dot) the tool accepts.
    pub input_types: &'static [&'static str],
    /// File types (extensions, no dot) the tool produces.
    pub output_types: &'static [&'static str],
    /// Minimum number of input files for a Run to be allowed.
    pub min_files: usize,
    /// Maximum number of input files (`None` = unlimited).
    pub max_files: Option<usize>,
    /// Verb + object label for the primary action button (ui-spec §5.4).
    pub run_label: &'static str,
    /// Intended icon symbol for the tool (M11d, approved palette pass).
    /// The bundled egui font (Ubuntu-Light) has no glyph for these
    /// geometric/dingbat characters, so the UI renders the tool's
    /// two-letter abbreviation in a coloured box instead (see
    /// `tool_abbrev` in app.rs) and keeps this field as the intended
    /// symbol for a future font that covers it. Never an emoji.
    pub glyph: char,
}

/// All tools known to the registry, in registry order.
pub static TOOLS: &[Tool] = &[
    Tool {
        id: "T-ORG-01",
        name: "Merge PDF",
        category: "Organize Pages",
        one_line: "Combine several PDFs into one document, in the order you choose.",
        task_sentence: "Combine PDFs into one",
        keywords: &[
            "merge",
            "combine",
            "join",
            "pdf",
            "gop",
            "ghep",
            "tron",
            "hop nhat",
            "gộp",
            "ghép",
            "trộn",
            "hợp nhất",
        ],
        synonyms: &[
            "combine pdfs",
            "join pdfs",
            "put pdfs together",
            "merge files",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 2,
        max_files: None,
        run_label: "Merge PDFs",
        glyph: '⧉',
    },
    Tool {
        id: "T-CMP-01",
        name: "Compress PDF",
        category: "Optimize & Repair",
        one_line: "Make a PDF smaller so it is easier to send or store.",
        task_sentence: "Make a PDF smaller",
        keywords: &[
            "compress",
            "shrink",
            "smaller",
            "reduce",
            "size",
            "pdf",
            "nen",
            "giam dung luong",
            "nén",
            "giảm dung lượng",
            "nho hon",
        ],
        synonyms: &[
            "make smaller",
            "shrink pdf",
            "reduce size",
            "reduce file size",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Compress PDF",
        glyph: '⤣',
    },
    // M23: the target-size variants (T-CMP-02..06) share the Compress
    // engine (compress-optimize.md §0: one implementation with a
    // target-size parameter). Each variant fixes its target; the job
    // runner maps the tool id to the target size
    // (pdf_core::target_size_for_tool). M24 adds T-CMP-07 (Compress
    // for Email) the same way, with the 10 MB target the team fixed
    // to resolve U-1 (see CHANGELOG 2026-12-11).
    Tool {
        id: "T-CMP-02",
        name: "Compress to 100 KB",
        category: "Optimize & Repair",
        one_line: "Shrink a PDF to about 100 KB.",
        task_sentence: "Shrink a PDF to about 100 KB",
        keywords: &[
            "compress",
            "shrink",
            "smaller",
            "reduce",
            "size",
            "100 kb",
            "100kb",
            "target size",
            "pdf",
            "nen",
            "giam dung luong",
            "nén",
            "giảm dung lượng",
            "nho hon",
        ],
        synonyms: &[
            "compress to 100 kb",
            "shrink pdf to 100 kb",
            "make pdf 100 kb",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Compress to 100 KB",
        glyph: '⤣',
    },
    Tool {
        id: "T-CMP-03",
        name: "Compress to 200 KB",
        category: "Optimize & Repair",
        one_line: "Shrink a PDF to about 200 KB.",
        task_sentence: "Shrink a PDF to about 200 KB",
        keywords: &[
            "compress",
            "shrink",
            "smaller",
            "reduce",
            "size",
            "200 kb",
            "200kb",
            "target size",
            "pdf",
            "nen",
            "giam dung luong",
            "nén",
            "giảm dung lượng",
            "nho hon",
        ],
        synonyms: &[
            "compress to 200 kb",
            "shrink pdf to 200 kb",
            "make pdf 200 kb",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Compress to 200 KB",
        glyph: '⤣',
    },
    Tool {
        id: "T-CMP-04",
        name: "Compress to 500 KB",
        category: "Optimize & Repair",
        one_line: "Shrink a PDF to about 500 KB.",
        task_sentence: "Shrink a PDF to about 500 KB",
        keywords: &[
            "compress",
            "shrink",
            "smaller",
            "reduce",
            "size",
            "500 kb",
            "500kb",
            "target size",
            "pdf",
            "nen",
            "giam dung luong",
            "nén",
            "giảm dung lượng",
            "nho hon",
        ],
        synonyms: &[
            "compress to 500 kb",
            "shrink pdf to 500 kb",
            "make pdf 500 kb",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Compress to 500 KB",
        glyph: '⤣',
    },
    Tool {
        id: "T-CMP-05",
        name: "Compress to 1 MB",
        category: "Optimize & Repair",
        one_line: "Shrink a PDF to about 1 MB.",
        task_sentence: "Shrink a PDF to about 1 MB",
        keywords: &[
            "compress",
            "shrink",
            "smaller",
            "reduce",
            "size",
            "1 mb",
            "1mb",
            "target size",
            "pdf",
            "nen",
            "giam dung luong",
            "nén",
            "giảm dung lượng",
            "nho hon",
        ],
        synonyms: &[
            "compress to 1 mb",
            "shrink pdf to 1 mb",
            "make pdf 1 mb",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Compress to 1 MB",
        glyph: '⤣',
    },
    Tool {
        id: "T-CMP-06",
        name: "Compress to 2 MB",
        category: "Optimize & Repair",
        one_line: "Shrink a PDF to about 2 MB.",
        task_sentence: "Shrink a PDF to about 2 MB",
        keywords: &[
            "compress",
            "shrink",
            "smaller",
            "reduce",
            "size",
            "2 mb",
            "2mb",
            "target size",
            "pdf",
            "nen",
            "giam dung luong",
            "nén",
            "giảm dung lượng",
            "nho hon",
        ],
        synonyms: &[
            "compress to 2 mb",
            "shrink pdf to 2 mb",
            "make pdf 2 mb",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Compress to 2 MB",
        glyph: '⤣',
    },
    Tool {
        id: "T-CMP-07",
        name: "Compress for Email",
        category: "Optimize & Repair",
        one_line: "Shrink a PDF to about 10 MB so it fits in an email attachment.",
        task_sentence: "Shrink a PDF so it fits in an email",
        keywords: &[
            "compress",
            "shrink",
            "smaller",
            "reduce",
            "size",
            "email",
            "mail",
            "attachment",
            "10 mb",
            "10mb",
            "target size",
            "pdf",
            "nen",
            "giam dung luong",
            "nén",
            "giảm dung lượng",
            "nho hon",
            "gui mail",
            "gửi mail",
        ],
        synonyms: &[
            "compress for email",
            "shrink pdf for email",
            "make pdf small enough to email",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Compress for Email",
        glyph: '⤣',
    },
    Tool {
        id: "T-ORG-02",
        name: "Split PDF",
        category: "Organize Pages",
        one_line: "Split one PDF into separate pages or page ranges.",
        task_sentence: "Split a PDF into pages",
        keywords: &[
            "split", "separate", "cut", "extract", "pages", "pdf", "tach", "cat", "chia", "tách",
            "cắt",
        ],
        synonyms: &["separate pages", "cut pdf", "divide pdf", "split pages"],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Split PDF",
        glyph: '✂',
    },
    Tool {
        id: "T-CFP-07",
        name: "PDF to Word",
        category: "Convert from PDF",
        one_line: "Turn a PDF into an editable Word document.",
        task_sentence: "Turn a PDF into Word",
        keywords: &[
            "pdf",
            "word",
            "docx",
            "doc",
            "convert",
            "chuyen sang word",
            "sang word",
            "chuyển sang word",
        ],
        synonyms: &[
            "pdf to docx",
            "convert to word",
            "turn into word",
            "export to word",
        ],
        input_types: &["pdf"],
        output_types: &["docx"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Convert to Word",
        glyph: 'W',
    },
    Tool {
        id: "T-C2P-04",
        name: "JPG to PDF",
        category: "Convert to PDF",
        one_line: "Turn JPG images into a PDF document.",
        task_sentence: "Turn JPG images into a PDF",
        keywords: &[
            "jpg",
            "jpeg",
            "image",
            "photo",
            "pdf",
            "convert",
            "anh",
            "hinh anh",
            "ảnh",
            "hình ảnh",
        ],
        synonyms: &[
            "jpg to pdf",
            "photo to pdf",
            "image to pdf",
            "picture to pdf",
        ],
        input_types: &["jpg", "jpeg", "png", "webp", "bmp", "tiff", "heic"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: None,
        run_label: "Convert to PDF",
        glyph: '▣',
    },
    Tool {
        id: "T-EDT-01",
        name: "Edit PDF",
        category: "Edit & Annotate",
        one_line: "Open a PDF to read it and mark it up.",
        task_sentence: "Edit a PDF",
        keywords: &[
            "edit",
            "editor",
            "view",
            "annotate",
            "pdf",
            "sua",
            "chinh sua",
            "sửa",
            "chỉnh sửa",
            "ghi chu",
        ],
        synonyms: &["edit pdf text", "annotate pdf", "mark up pdf", "pdf editor"],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Edit PDF",
        glyph: '✎',
    },
    Tool {
        id: "T-C2P-01",
        name: "Word to PDF",
        category: "Convert to PDF",
        one_line: "Turn a Word document into a PDF.",
        task_sentence: "Turn Word into a PDF",
        keywords: &[
            "word",
            "docx",
            "doc",
            "pdf",
            "convert",
            "chuyen word sang pdf",
            "chuyển word sang pdf",
        ],
        synonyms: &[
            "word to pdf",
            "docx to pdf",
            "doc to pdf",
            "convert word to pdf",
        ],
        input_types: &["docx", "doc"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: None,
        run_label: "Convert to PDF",
        glyph: 'W',
    },
    Tool {
        id: "T-EDT-07",
        name: "Sign PDF",
        category: "Edit & Annotate",
        one_line: "Add a visible signature to a PDF.",
        task_sentence: "Sign a PDF",
        keywords: &["sign", "signature", "pdf", "ky", "chu ky", "ký", "chữ ký"],
        synonyms: &[
            "add signature",
            "sign document",
            "electronic signature",
            "e-sign",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Sign PDF",
        glyph: '✍',
    },
    Tool {
        id: "T-ORG-09",
        name: "Rotate PDF",
        category: "Organize Pages",
        one_line: "Turn the pages of a PDF to the right way up.",
        task_sentence: "Rotate a PDF",
        keywords: &[
            "rotate",
            "turn",
            "orientation",
            "upside",
            "pdf",
            "xoay",
            "lat",
            "quay",
        ],
        synonyms: &[
            "rotate pages",
            "turn pages",
            "fix orientation",
            "rotate pdf pages",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        // T-ORG-09 takes one or more PDFs (organize-manage.md §T-ORG-09
        // Inputs; batch = one output per input). M9 wires the batch
        // (was Some(1) in M7/M8, when the runner only took one file).
        max_files: None,
        run_label: "Rotate PDF",
        glyph: '↻',
    },
    Tool {
        id: "T-CFP-01",
        name: "PDF to JPG",
        category: "Convert from PDF",
        one_line: "Turn PDF pages into JPG images.",
        task_sentence: "Turn a PDF into JPG images",
        keywords: &[
            "pdf",
            "jpg",
            "jpeg",
            "image",
            "convert",
            "anh",
            "hinh anh",
            "ảnh",
            "hình ảnh",
        ],
        synonyms: &[
            "pdf to jpg image",
            "save as jpg",
            "export jpg",
            "convert to jpg",
        ],
        input_types: &["pdf"],
        output_types: &["jpg"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Convert to JPG",
        glyph: '▣',
    },
    Tool {
        id: "T-CFP-12",
        name: "PDF to Text",
        category: "Convert from PDF",
        one_line: "Pull the plain text out of a PDF.",
        task_sentence: "Get the text out of a PDF",
        keywords: &[
            "pdf",
            "text",
            "txt",
            "extract",
            "convert",
            "van ban",
            "trich xuat",
            "văn bản",
            "trích xuất",
            "lay chu",
            "lấy chữ",
        ],
        synonyms: &[
            "extract text",
            "pdf to txt",
            "copy text from pdf",
            "get text",
        ],
        input_types: &["pdf"],
        output_types: &["txt"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Extract Text",
        glyph: '▤',
    },
    Tool {
        id: "T-OCR-01",
        name: "OCR PDF",
        category: "Optimize & Repair",
        one_line: "Make scanned pages searchable by recognising their text.",
        task_sentence: "Make a scanned PDF searchable",
        keywords: &[
            "ocr",
            "scan",
            "searchable",
            "recognise",
            "text",
            "pdf",
            "quet",
            "nhan dang chu",
            "quét",
            "nhận dạng chữ",
        ],
        synonyms: &[
            "scan to text",
            "recognise text",
            "make searchable",
            "ocr scan",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Run OCR",
        glyph: '◐',
    },
    Tool {
        id: "T-ORG-03",
        name: "PDF Multi Tool",
        category: "Organize Pages",
        one_line: "Merge, split, reorder, rotate, delete, duplicate and extract pages in one place.",
        task_sentence: "Fix up pages in one place",
        keywords: &[
            "multi",
            "all in one",
            "organize",
            "reorder",
            "duplicate",
            "delete",
            "pages",
            "pdf",
            "sap xep",
            "sao chep",
            "xoa trang",
            "doi thu tu",
            "sắp xếp",
            "xóa trang",
            "đổi thứ tự",
        ],
        synonyms: &[
            "page toolkit",
            "organize pages",
            "page manager",
            "all-in-one pages",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        // T-ORG-03 takes one or more PDFs (organize-manage.md §T-ORG-03
        // Inputs); the M9 runner builds the working list over all of
        // them. (Was Some(1) in M7/M8, before the engine existed.)
        max_files: None,
        run_label: "Organize Pages",
        glyph: '⧉',
    },
    Tool {
        id: "T-ORG-04",
        name: "Duplicate & Organize",
        category: "Organize Pages",
        one_line: "Copy pages, put them in the order you want, and remove the ones you do not need.",
        task_sentence: "Copy and reorder pages",
        keywords: &[
            "duplicate",
            "copy",
            "reorder",
            "organize",
            "delete",
            "pages",
            "pdf",
            "nhan ban",
            "sao chep",
            "sap xep",
            "xoa trang",
            "nhân bản",
            "sắp xếp",
            "xóa trang",
        ],
        synonyms: &[
            "copy pages",
            "reorder pages",
            "arrange pages",
            "duplicate pages",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Organize Pages",
        glyph: '⧉',
    },
    Tool {
        id: "T-SEC-01",
        name: "Protect PDF",
        category: "Secure & Share",
        one_line: "Lock a PDF with a password so only people who know it can open it.",
        task_sentence: "Lock a PDF with a password",
        keywords: &[
            "protect",
            "password",
            "lock",
            "encrypt",
            "secure",
            "pdf",
            "khoa",
            "mat khau",
            "bao mat",
            "khóa",
            "mật khẩu",
            "bảo mật",
        ],
        synonyms: &[
            "lock pdf",
            "password protect",
            "encrypt pdf",
            "set password",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Protect PDF",
        glyph: '⚿',
    },
    Tool {
        id: "T-SEC-02",
        name: "Unlock PDF",
        category: "Secure & Share",
        one_line: "Remove the open password from a PDF you already know the password for.",
        task_sentence: "Remove a PDF password",
        keywords: &[
            "unlock",
            "remove password",
            "decrypt",
            "pdf",
            "mo khoa",
            "go mat khau",
            "bo khoa",
            "mở khóa",
            "gỡ mật khẩu",
            "bỏ khóa",
        ],
        synonyms: &[
            "remove password",
            "open locked pdf",
            "decrypt pdf",
            "unlock locked pdf",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Unlock PDF",
        glyph: '⚿',
    },
    Tool {
        id: "T-SEC-08",
        name: "Digital Signature",
        category: "Secure & Share",
        one_line: "Sign a PDF with your own X.509 certificate so anyone can check who signed it and whether it changed since.",
        task_sentence: "Sign a PDF with a certificate",
        keywords: &[
            "digital signature",
            "sign",
            "certificate",
            "x509",
            "pkcs7",
            "cms",
            "pfx",
            "p12",
            "pdf",
            "ky so",
            "chu ky so",
            "chung thu",
            "ký số",
            "chữ ký số",
            "chứng thư",
        ],
        synonyms: &[
            "sign pdf with certificate",
            "digitally sign pdf",
            "certificate signature",
            "x509 sign pdf",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Sign with Certificate",
        glyph: '✒',
    },
    Tool {
        id: "T-SEC-09",
        name: "Validate Signature",
        category: "Secure & Share",
        one_line: "Check a PDF's digital signatures: who signed it, whether it changed since, and whether the certificate was valid then.",
        task_sentence: "Check a PDF's digital signatures",
        keywords: &[
            "validate signature",
            "verify signature",
            "check signature",
            "certificate",
            "pdf",
            "kiem tra chu ky",
            "xac minh chu ky",
            "kiểm tra chữ ký",
            "xác minh chữ ký",
        ],
        synonyms: &[
            "verify digital signature",
            "check pdf signature",
            "validate pdf signature",
            "is this signature valid",
        ],
        input_types: &["pdf"],
        output_types: &["txt"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Validate Signature",
        glyph: '✓',
    },
    Tool {
        id: "T-C2P-11",
        name: "Images to PDF",
        category: "Convert to PDF",
        one_line: "Build one PDF from a set of images, even in mixed formats.",
        task_sentence: "Turn a set of images into one PDF",
        keywords: &[
            "images",
            "photos",
            "pictures",
            "jpg",
            "png",
            "webp",
            "pdf",
            "convert",
            "anh",
            "hinh anh",
            "chuyen anh",
            "ảnh",
            "hình ảnh",
            "chuyển ảnh",
        ],
        synonyms: &[
            "photos to pdf",
            "pictures to pdf",
            "image to pdf",
            "make pdf from images",
        ],
        input_types: &["jpg", "jpeg", "png", "webp", "bmp", "tiff", "heic", "gif"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: None,
        run_label: "Convert to PDF",
        glyph: '▣',
    },
    Tool {
        id: "T-CFP-02",
        name: "PDF to PNG",
        category: "Convert from PDF",
        one_line: "Save each page of a PDF as a PNG image.",
        task_sentence: "Save PDF pages as PNG images",
        keywords: &[
            "pdf",
            "png",
            "image",
            "convert",
            "anh",
            "chuyen sang png",
            "ảnh",
            "chuyển sang png",
        ],
        synonyms: &[
            "pdf to png image",
            "save as png",
            "export png",
            "convert to png",
        ],
        input_types: &["pdf"],
        output_types: &["png"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Convert to PNG",
        glyph: '▣',
    },
    Tool {
        id: "T-CFP-03",
        name: "PDF to WebP",
        category: "Convert from PDF",
        one_line: "Save each page of a PDF as a WebP image.",
        task_sentence: "Save PDF pages as WebP images",
        keywords: &[
            "pdf",
            "webp",
            "image",
            "convert",
            "anh",
            "chuyen sang webp",
            "ảnh",
            "chuyển sang webp",
        ],
        synonyms: &[
            "pdf to webp image",
            "save as webp",
            "export webp",
            "convert to webp",
        ],
        input_types: &["pdf"],
        output_types: &["webp"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Convert to WebP",
        glyph: '▣',
    },
    Tool {
        id: "T-CFP-04",
        name: "PDF to BMP",
        category: "Convert from PDF",
        one_line: "Save each page of a PDF as a BMP image.",
        task_sentence: "Save PDF pages as BMP images",
        keywords: &[
            "pdf",
            "bmp",
            "image",
            "convert",
            "anh",
            "chuyen sang bmp",
            "ảnh",
            "chuyển sang bmp",
        ],
        synonyms: &[
            "pdf to bmp image",
            "save as bmp",
            "export bmp",
            "convert to bmp",
        ],
        input_types: &["pdf"],
        output_types: &["bmp"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Convert to BMP",
        glyph: '▣',
    },
    Tool {
        id: "T-CFP-05",
        name: "PDF to TIFF",
        category: "Convert from PDF",
        one_line: "Save each page of a PDF as a TIFF image.",
        task_sentence: "Save PDF pages as TIFF images",
        keywords: &[
            "pdf",
            "tiff",
            "image",
            "convert",
            "anh",
            "chuyen sang tiff",
            "ảnh",
            "chuyển sang tiff",
        ],
        synonyms: &[
            "pdf to tiff image",
            "save as tiff",
            "export tiff",
            "convert to tiff",
        ],
        input_types: &["pdf"],
        output_types: &["tiff"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Convert to TIFF",
        glyph: '▣',
    },
    Tool {
        id: "T-CFP-06",
        name: "PDF to SVG",
        category: "Convert from PDF",
        one_line: "Save each page of a PDF as a scalable vector graphic.",
        task_sentence: "Save PDF pages as SVG graphics",
        keywords: &[
            "pdf",
            "svg",
            "vector",
            "convert",
            "anh",
            "chuyen sang svg",
            "ảnh",
            "chuyển sang svg",
        ],
        synonyms: &[
            "pdf to svg image",
            "save as svg",
            "export svg",
            "convert to svg",
        ],
        input_types: &["pdf"],
        output_types: &["svg"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Convert to SVG",
        glyph: '▣',
    },
    Tool {
        id: "T-EDT-04",
        name: "Watermark PDF",
        category: "Edit & Annotate",
        one_line: "Stamp text or an image across the pages of a PDF.",
        task_sentence: "Add a watermark to a PDF",
        keywords: &[
            "watermark",
            "stamp",
            "draft",
            "confidential",
            "overlay",
            "pdf",
            "dong dau",
            "dau mo",
            "chu mo",
            "đóng dấu",
            "dấu mờ",
            "chữ mờ",
        ],
        synonyms: &[
            "add watermark",
            "stamp pdf",
            "mark as draft",
            "watermark pages",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Add Watermark",
        glyph: '◍',
    },
    Tool {
        id: "T-ORG-25",
        name: "Page Numbers",
        category: "Organize Pages",
        one_line: "Stamp page numbers onto the pages of a PDF.",
        task_sentence: "Add page numbers to a PDF",
        keywords: &[
            "page",
            "numbers",
            "numbering",
            "number",
            "pdf",
            "danh so trang",
            "so trang",
            "đánh số trang",
            "số trang",
        ],
        synonyms: &[
            "add page numbers",
            "number pages",
            "stamp page numbers",
            "paginate pdf",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Add Page Numbers",
        glyph: '№',
    },
    Tool {
        id: "T-ORG-06",
        name: "Delete Pages",
        category: "Organize Pages",
        one_line: "Remove chosen pages from a PDF and keep the rest.",
        task_sentence: "Delete pages from a PDF",
        keywords: &[
            "delete",
            "remove",
            "pages",
            "pdf",
            "xoa",
            "xoa trang",
            "go bo",
            "xóa",
            "xóa trang",
            "gỡ bỏ",
        ],
        synonyms: &[
            "remove pages",
            "delete pdf pages",
            "drop pages",
            "take pages out",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Delete Pages",
        glyph: '✕',
    },
    Tool {
        id: "T-ORG-05",
        name: "Extract Pages",
        category: "Organize Pages",
        one_line: "Save selected pages of a PDF as new files.",
        task_sentence: "Extract pages from a PDF",
        keywords: &[
            "extract",
            "pages",
            "pull",
            "save",
            "pdf",
            "trich",
            "tach trang",
            "lay trang",
            "trích",
            "tách trang",
            "lấy trang",
        ],
        synonyms: &[
            "extract pdf pages",
            "pull pages out",
            "save selected pages",
            "take pages out",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Extract Pages",
        glyph: '⤴',
    },
    Tool {
        id: "T-EDT-03",
        name: "Crop PDF",
        category: "Edit & Annotate",
        one_line: "Trim the margins of a PDF's pages.",
        task_sentence: "Crop the margins of a PDF",
        keywords: &[
            "crop",
            "trim",
            "margins",
            "cut",
            "pdf",
            "cat",
            "cat le",
            "cat vien",
            "cắt",
            "cắt lề",
            "cắt viền",
        ],
        synonyms: &[
            "crop pdf pages",
            "trim margins",
            "cut off margins",
            "crop pages",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Crop PDF",
        glyph: '◧',
    },
    Tool {
        id: "T-EDT-06",
        name: "Header & Footer",
        category: "Edit & Annotate",
        one_line: "Add repeated header and footer text to the pages of a PDF.",
        task_sentence: "Add a header and footer to a PDF",
        keywords: &[
            "header",
            "footer",
            "top",
            "bottom",
            "title",
            "pdf",
            "tieu de",
            "chan trang",
            "dau trang",
            "tiêu đề",
            "chân trang",
            "đầu trang",
        ],
        synonyms: &[
            "add header footer",
            "page header",
            "page footer",
            "add running title",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Add Header & Footer",
        glyph: '☰',
    },
    // M20 — Office + PDF/A + HTML tools. T-CFP-16 (PDF to
    // PowerPoint) and T-C2P-34 (HTML to PDF) are new ids: the
    // inventory has no PDF-to-PowerPoint tool and no HTML tool.
    Tool {
        id: "T-CFP-08",
        name: "PDF to Excel",
        category: "Convert from PDF",
        one_line: "Turn a PDF into an Excel spreadsheet.",
        task_sentence: "Turn a PDF into Excel",
        keywords: &[
            "pdf",
            "excel",
            "xlsx",
            "xls",
            "spreadsheet",
            "convert",
            "chuyen sang excel",
            "sang excel",
            "chuyển sang excel",
            "bang tinh",
            "bảng tính",
        ],
        synonyms: &[
            "pdf to xlsx",
            "convert to excel",
            "turn into excel",
            "export to excel",
        ],
        input_types: &["pdf"],
        output_types: &["xlsx"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Convert to Excel",
        glyph: 'X',
    },
    Tool {
        id: "T-CFP-16",
        name: "PDF to PowerPoint",
        category: "Convert from PDF",
        one_line: "Turn a PDF into an editable PowerPoint presentation.",
        task_sentence: "Turn a PDF into PowerPoint",
        keywords: &[
            "pdf",
            "powerpoint",
            "pptx",
            "ppt",
            "presentation",
            "slides",
            "convert",
            "chuyen sang powerpoint",
            "chuyển sang powerpoint",
            "trinh chieu",
            "trình chiếu",
        ],
        synonyms: &[
            "pdf to pptx",
            "convert to powerpoint",
            "turn into powerpoint",
            "export to powerpoint",
        ],
        input_types: &["pdf"],
        output_types: &["pptx"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Convert to PowerPoint",
        glyph: 'P',
    },
    Tool {
        id: "T-C2P-02",
        name: "Excel to PDF",
        category: "Convert to PDF",
        one_line: "Turn an Excel spreadsheet into a PDF.",
        task_sentence: "Turn Excel into a PDF",
        keywords: &[
            "excel",
            "xlsx",
            "xls",
            "spreadsheet",
            "pdf",
            "convert",
            "chuyen excel sang pdf",
            "chuyển excel sang pdf",
            "bang tinh",
            "bảng tính",
        ],
        synonyms: &[
            "excel to pdf",
            "xlsx to pdf",
            "xls to pdf",
            "convert excel to pdf",
        ],
        input_types: &["xlsx", "xls"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: None,
        run_label: "Convert to PDF",
        glyph: 'X',
    },
    Tool {
        id: "T-C2P-03",
        name: "PowerPoint to PDF",
        category: "Convert to PDF",
        one_line: "Turn a PowerPoint presentation into a PDF.",
        task_sentence: "Turn PowerPoint into a PDF",
        keywords: &[
            "powerpoint",
            "pptx",
            "ppt",
            "presentation",
            "slides",
            "pdf",
            "convert",
            "chuyen powerpoint sang pdf",
            "chuyển powerpoint sang pdf",
            "trinh chieu",
            "trình chiếu",
        ],
        synonyms: &[
            "powerpoint to pdf",
            "pptx to pdf",
            "ppt to pdf",
            "convert powerpoint to pdf",
        ],
        input_types: &["pptx", "ppt"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: None,
        run_label: "Convert to PDF",
        glyph: 'P',
    },
    Tool {
        id: "T-CMP-08",
        name: "PDF to PDF/A",
        category: "Optimize & Repair",
        one_line: "Save a PDF as a PDF/A archive file.",
        task_sentence: "Save a PDF as PDF/A",
        keywords: &[
            "pdf",
            "pdfa",
            "archive",
            "archival",
            "standard",
            "convert",
            "luu tru",
            "lưu trữ",
        ],
        synonyms: &[
            "pdf to pdfa",
            "convert to pdfa",
            "archive pdf",
            "save as pdfa",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Convert to PDF/A",
        glyph: 'A',
    },
    Tool {
        id: "T-C2P-34",
        name: "HTML to PDF",
        category: "Convert to PDF",
        one_line: "Turn a web page or HTML file into a PDF.",
        task_sentence: "Turn HTML into a PDF",
        keywords: &[
            "html",
            "htm",
            "web",
            "webpage",
            "website",
            "pdf",
            "convert",
            "trang web",
            "chuyen html sang pdf",
            "chuyển html sang pdf",
        ],
        synonyms: &[
            "html to pdf",
            "webpage to pdf",
            "website to pdf",
            "convert html to pdf",
        ],
        input_types: &["html", "htm"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: None,
        run_label: "Convert to PDF",
        glyph: 'H',
    },
    Tool {
        id: "T-SEC-11",
        name: "Redact PDF",
        category: "Secure & Share",
        one_line: "Black out sensitive text and images — removed for good, not just covered.",
        task_sentence: "Redact sensitive parts of a PDF",
        keywords: &[
            "redact",
            "black out",
            "remove text",
            "hide",
            "sensitive",
            "personal",
            "private",
            "che",
            "an",
            "xoa",
            "che giấu",
            "che dau",
        ],
        synonyms: &[
            "black out text",
            "remove sensitive text",
            "hide personal data",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Redact PDF",
        glyph: 'R',
    },
    Tool {
        id: "T-CMP-13",
        name: "Repair PDF",
        category: "Optimize & Repair",
        one_line: "Recover a damaged PDF so it opens again.",
        task_sentence: "Repair a damaged PDF",
        keywords: &[
            "repair",
            "fix",
            "recover",
            "damaged",
            "broken",
            "corrupt",
            "sua",
            "khoi phuc",
            "sửa",
            "khôi phục",
            "hỏng",
        ],
        synonyms: &[
            "fix broken pdf",
            "recover damaged pdf",
            "repair corrupt pdf",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: Some(1),
        run_label: "Repair PDF",
        glyph: 'F',
    },
    Tool {
        id: "T-VEW-02",
        name: "Compare PDFs",
        category: "Organize Pages",
        one_line: "Show what changed between two versions of a PDF.",
        task_sentence: "Compare two PDFs",
        keywords: &[
            "compare",
            "diff",
            "difference",
            "changes",
            "old",
            "new",
            "version",
            "so sanh",
            "so sánh",
            "khác biệt",
        ],
        synonyms: &[
            "compare pdf files",
            "find differences",
            "diff pdf",
        ],
        input_types: &["pdf"],
        output_types: &["pdf"],
        min_files: 2,
        max_files: Some(2),
        run_label: "Compare PDFs",
        glyph: 'C',
    },
    Tool {
        id: "T-C2P-35",
        name: "Scan to PDF",
        category: "Convert to PDF",
        one_line: "Turn scanned pages and photos into a PDF.",
        task_sentence: "Scan pages into a PDF",
        keywords: &[
            "scan",
            "scanner",
            "scanned",
            "photo",
            "image",
            "pdf",
            "quet",
            "quét",
        ],
        synonyms: &[
            "scan to pdf",
            "scanner to pdf",
            "scan pages",
        ],
        input_types: &["jpg", "jpeg", "png", "webp", "bmp", "tiff", "heic"],
        output_types: &["pdf"],
        min_files: 1,
        max_files: None,
        run_label: "Convert to PDF",
        glyph: 'S',
    },
    // M25 — organize defaults (boss order 17/12: department work).
    Tool {
        id: "T-ORG-07",
        name: "Add Blank Page",
        category: "Organize Pages",
        one_line: "Add a blank page at the end of a PDF, the same size as the last page.",
        task_sentence: "Add a blank page to a PDF",
        keywords: &["blank","empty","page","insert","add","pdf","trang trong","them trang","trang trắng","thêm trang"],
        synonyms: &["add blank page","insert empty page","append blank page"],
        input_types: &["pdf"], output_types: &["pdf"], min_files: 1, max_files: Some(1),
        run_label: "Add Blank Page", glyph: '▭',
    },
    Tool {
        id: "T-ORG-08",
        name: "Reverse Pages",
        category: "Organize Pages",
        one_line: "Flip the order of all pages in a PDF.",
        task_sentence: "Reverse the pages of a PDF",
        keywords: &["reverse","flip","order","pages","pdf","dao trang","dao nguoc","đảo trang","đảo ngược"],
        synonyms: &["reverse pdf pages","flip page order","invert pages"],
        input_types: &["pdf"], output_types: &["pdf"], min_files: 1, max_files: Some(1),
        run_label: "Reverse Pages", glyph: '⇅',
    },
    Tool {
        id: "T-ORG-11",
        name: "Alternate & Mix",
        category: "Organize Pages",
        one_line: "Weave pages from two or more PDFs together in turn.",
        task_sentence: "Mix pages from PDFs in turn",
        keywords: &["alternate","mix","interleave","weave","pages","pdf","tron trang","xen ke","trộn trang","xen kẽ"],
        synonyms: &["alternate pdf pages","interleave pdfs","mix pdf pages"],
        input_types: &["pdf"], output_types: &["pdf"], min_files: 2, max_files: None,
        run_label: "Alternate & Mix", glyph: '≋',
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

// ---------------------------------------------------------------------------
// Localised views (M11f)
// ---------------------------------------------------------------------------
//
// The registry itself stays the English source of truth for search
// (matching runs on the English names plus the keyword/synonym keys,
// which already include Vietnamese search words). The functions
// below render the registry in the UI language, from the
// `i18n::RegistryStrings` table. Every accessor falls back to the
// registry's English value for an unknown id/category/heading, so a
// caller never has to handle `None` — and the English fallback is
// exactly what the UI showed before M11f.

/// Localised display strings for one tool, or `None` for an unknown id.
pub fn tool_text_in(lang: Language, tool_id: &str) -> Option<&'static i18n::ToolText> {
    i18n::tool_text(lang, tool_id)
}

/// Localised display name of a tool (English fallback).
pub fn localized_name(lang: Language, tool: &Tool) -> &'static str {
    tool_text_in(lang, tool.id).map_or(tool.name, |t| t.name)
}

/// Localised one-line description of a tool (English fallback).
pub fn localized_one_line(lang: Language, tool: &Tool) -> &'static str {
    tool_text_in(lang, tool.id).map_or(tool.one_line, |t| t.one_line)
}

/// Localised task sentence of a tool (English fallback).
pub fn localized_task_sentence(lang: Language, tool: &Tool) -> &'static str {
    tool_text_in(lang, tool.id).map_or(tool.task_sentence, |t| t.task_sentence)
}

/// Localised Run-button label of a tool (English fallback).
pub fn localized_run_label(lang: Language, tool: &Tool) -> &'static str {
    tool_text_in(lang, tool.id).map_or(tool.run_label, |t| t.run_label)
}

/// Localised name of a browse category (English fallback).
/// `category_en` is the English name as stored in the registry.
pub fn localized_category(lang: Language, category_en: &'static str) -> &'static str {
    i18n::category_name(lang, category_en).unwrap_or(category_en)
}

/// Localised palette heading (English fallback).
pub fn localized_palette_heading(lang: Language, heading_en: &'static str) -> &'static str {
    i18n::palette_heading(lang, heading_en).unwrap_or(heading_en)
}

// ---------------------------------------------------------------------------
// Matching helpers (ui-spec §3.4)
// ---------------------------------------------------------------------------

/// Map one character to its diacritic-free base letter, or `None` to drop
/// it (combining marks). Lowercase input is expected; `fold` lowercases
/// first. Covers Vietnamese precomposed vowels plus the common Latin
/// accented letters; anything unlisted passes through unchanged.
fn fold_char(c: char) -> Option<char> {
    match c {
        // Combining diacritical marks (U+0300–U+036F): drop.
        '\u{0300}'..='\u{036f}' => None,
        'đ' => Some('d'),
        'à' | 'á' | 'â' | 'ã' | 'ả' | 'ạ' | 'ă' | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' | 'ấ' | 'ầ' | 'ẩ'
        | 'ẫ' | 'ậ' | 'ä' | 'å' | 'ā' => Some('a'),
        'è' | 'é' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' | 'ẻ' | 'ẹ' | 'ẽ' | 'ë' | 'ē' => {
            Some('e')
        }
        'ì' | 'í' | 'î' | 'ĩ' | 'ỉ' | 'ị' | 'ï' | 'ī' => Some('i'),
        'ò' | 'ó' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ' | 'ở' | 'ỡ' | 'ợ' | 'ỏ'
        | 'ọ' | 'õ' | 'ö' | 'ō' | 'ø' => Some('o'),
        'ù' | 'ú' | 'û' | 'ũ' | 'ủ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' | 'ü' | 'ū' => {
            Some('u')
        }
        'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' | 'ÿ' => Some('y'),
        'ñ' => Some('n'),
        'ç' => Some('c'),
        other => Some(other),
    }
}

/// Lowercase and strip diacritics, so "gop" matches "gộp" and vice versa
/// (ui-spec §3.4). No new dependency: a small hand-rolled fold.
fn fold(s: &str) -> String {
    s.to_lowercase().chars().filter_map(fold_char).collect()
}

/// Split folded text into words (anything that is not a letter or digit
/// is a separator).
fn words(s: &str) -> Vec<&str> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect()
}

/// Damerau-Levenshtein distance (optimal string alignment: one adjacent
/// transposition costs 1) between two char slices. Query words are
/// short, so the full table is cheap.
fn damerau_levenshtein(a: &[char], b: &[char]) -> usize {
    let n = a.len();
    let m = b.len();
    if n == 0 {
        return m;
    }
    if m == 0 {
        return n;
    }
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for i in 0..=n {
        d[i][0] = i;
    }
    for j in 0..=m {
        d[0][j] = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = v;
        }
    }
    d[n][m]
}

/// One-typo tolerance (ui-spec §3.4): a single wrong, missing, extra, or
/// transposed character in a query word still matches.
fn one_typo(a: &str, b: &str) -> bool {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    damerau_levenshtein(&a_chars, &b_chars) <= 1
}

// ---------------------------------------------------------------------------
// Ranking (ui-spec §3.3)
// ---------------------------------------------------------------------------

/// Match tiers, lowest first. Fuzzy (one-typo) matches live at
/// `base tier + FUZZY_OFFSET`, so they always rank below every exact
/// match of any tier (ui-spec §3.4: fuzzy never outranks an exact
/// match).
const FUZZY_OFFSET: u8 = 5;

/// Best exact (whole-query) tier for a tool, or `None` if the folded
/// query does not match anywhere. Tier order (ui-spec §3.3):
/// 0 exact/prefix name, 1 name substring, 2 keyword/synonym/format,
/// 3 task phrase, 4 description.
fn whole_query_tier(tool: &Tool, query: &str) -> Option<u8> {
    let name = fold(tool.name);
    if name.starts_with(query) {
        return Some(0);
    }
    if name.contains(query) {
        return Some(1);
    }
    let term_matches = |terms: &[&'static str]| terms.iter().any(|t| fold(t).contains(query));
    if term_matches(tool.keywords)
        || term_matches(tool.synonyms)
        || term_matches(tool.input_types)
        || term_matches(tool.output_types)
    {
        return Some(2);
    }
    if fold(tool.task_sentence).contains(query) {
        return Some(3);
    }
    if fold(tool.one_line).contains(query) {
        return Some(4);
    }
    None
}

/// Best tier for one query word against one candidate word, given the
/// candidate's exact tier. An exact/prefix hit keeps its tier; a
/// one-typo hit takes the tier + `FUZZY_OFFSET`.
fn word_tier(query_word: &str, candidate_word: &str, exact_tier: u8) -> Option<u8> {
    if candidate_word == query_word || candidate_word.starts_with(query_word) {
        Some(exact_tier)
    } else if candidate_word.contains(query_word) {
        // Substring inside a single word only counts for names (tier 1);
        // for keyword/task/description words it is not an exact hit.
        if exact_tier == 1 { Some(1) } else { None }
    } else if one_typo(query_word, candidate_word) {
        Some(exact_tier + FUZZY_OFFSET)
    } else {
        None
    }
}

/// Best tier for one query word across all of a tool's candidate words.
/// Name words are tier 0/1, keyword/synonym/format words tier 2, task
/// words tier 3, description words tier 4.
fn best_word_tier(tool: &Tool, query_word: &str) -> Option<u8> {
    let mut best: Option<u8> = None;
    let mut consider = |tier: Option<u8>| {
        if let Some(t) = tier {
            best = Some(best.map_or(t, |b| b.min(t)));
        }
    };
    for w in words(&fold(tool.name)) {
        // Name word: exact/prefix is tier 0, substring is tier 1.
        if w == query_word || w.starts_with(query_word) {
            consider(Some(0));
        } else {
            consider(word_tier(query_word, w, 1));
        }
    }
    for terms in [
        tool.keywords,
        tool.synonyms,
        tool.input_types,
        tool.output_types,
    ] {
        for t in terms {
            for w in words(&fold(t)) {
                consider(word_tier(query_word, w, 2));
            }
        }
    }
    for w in words(&fold(tool.task_sentence)) {
        consider(word_tier(query_word, w, 3));
    }
    for w in words(&fold(tool.one_line)) {
        consider(word_tier(query_word, w, 4));
    }
    best
}

/// Best tier for a (folded, non-empty) query against a tool, or `None`
/// if it does not match. Whole-query substring matching is tried first;
/// if that fails, every query word must match some candidate word
/// (exactly or with one typo), and the tool's tier is the worst
/// per-word tier, so a fuzzy word never outranks an exact one.
fn match_tier(tool: &Tool, folded_query: &str) -> Option<u8> {
    if let Some(tier) = whole_query_tier(tool, folded_query) {
        return Some(tier);
    }
    let query_words = words(folded_query);
    if query_words.is_empty() {
        return None;
    }
    let mut worst: u8 = 0;
    for qw in query_words {
        match best_word_tier(tool, qw) {
            Some(t) => worst = worst.max(t),
            None => return None,
        }
    }
    Some(worst)
}

/// Boost rank on an equal text-match tier (ui-spec §3.5): favourites
/// first, then used tools, then unused tools.
fn boost_rank(id: &str, used: &[&str], favourites: &[&str]) -> u8 {
    if favourites.contains(&id) {
        0
    } else if used.contains(&id) {
        1
    } else {
        2
    }
}

/// Shared ranking core: score every tool, sort by (tier, boost,
/// registry order), take `max`. An empty query returns the Most
/// Popular six (ui-spec §3.6).
fn search_ranked(
    query: &str,
    max: usize,
    used: &[&str],
    favourites: &[&str],
) -> Vec<&'static Tool> {
    let folded = fold(query.trim());
    if folded.is_empty() {
        return MOST_POPULAR
            .iter()
            .filter_map(|id| tool_by_id(id))
            .take(max)
            .collect();
    }
    let mut scored: Vec<(u8, u8, usize, &Tool)> = TOOLS
        .iter()
        .enumerate()
        .filter_map(|(index, tool)| {
            let tier = match_tier(tool, &folded)?;
            let boost = boost_rank(tool.id, used, favourites);
            Some((tier, boost, index, tool))
        })
        .collect();
    scored.sort_by_key(|(tier, boost, index, _)| (*tier, *boost, *index));
    scored
        .into_iter()
        .map(|(_, _, _, tool)| tool)
        .take(max)
        .collect()
}

/// Search over name, synonyms, keywords, formats, task sentence, and
/// one-line description, ranked by the tiers of ui-spec §3.3 (highest
/// to lowest): exact/prefix name match, name-substring match,
/// keyword/synonym/format match, task-phrase match, description match.
/// Matching is case- and diacritic-insensitive and tolerates one typo
/// per query word (ui-spec §3.4); fuzzy matches always rank below
/// exact matches. Within a tier, registry order wins. Returns at most
/// `max` results. An empty query returns the Most Popular six
/// (ui-spec §3.6: the palette is a useful launcher with an empty query
/// too).
pub fn search_tools(query: &str, max: usize) -> Vec<&'static Tool> {
    search_ranked(query, max, &[], &[])
}

/// Same as [`search_tools`], but on an equal text-match tier a used
/// tool ranks above an unused one, and a favourited tool ranks above a
/// merely-used one (ui-spec §3.5). Boost changes order only; it never
/// hides a better text match.
pub fn search_tools_boosted(
    query: &str,
    max: usize,
    used: &[&str],
    favourites: &[&str],
) -> Vec<&'static Tool> {
    search_ranked(query, max, used, favourites)
}

// ---------------------------------------------------------------------------
// Grouped search (ui-spec §3.2–§3.3)
// ---------------------------------------------------------------------------

/// One group of palette results: a heading plus the tools shown
/// beneath it (ui-spec §3.2). The heading is never a selectable row —
/// Enter opens a tool, never a heading. An empty heading means the
/// group is the plain ranked list, shown without a heading.
#[derive(Debug, Clone)]
pub struct SearchGroup {
    pub heading: &'static str,
    pub tools: Vec<&'static Tool>,
}

/// Categories whose name the (folded) query names, in `CATEGORIES`
/// order, or an empty vec.
///
/// A query names a category when it matches the full category name
/// from the start: exactly ("organize pages"), as a prefix
/// ("organize", "convert to"), or with one typo per word
/// ("organize pagse", "orgnize pages") — the §3.4 rules applied to
/// the name's words in order, so a query must cover the name from
/// its first word. A lone later word ("pages", "pdf", "to") does NOT
/// name a category: it is a substring of a name, not the name.
/// "convert" therefore names both "Convert to PDF" and
/// "Convert from PDF", in that order.
fn matching_categories(folded_query: &str) -> Vec<&'static str> {
    let query_words = words(folded_query);
    if query_words.is_empty() {
        return Vec::new();
    }
    CATEGORIES
        .iter()
        .copied()
        .filter(|cat| {
            let folded = fold(cat);
            if folded == folded_query || folded.starts_with(folded_query) {
                return true;
            }
            let cat_words = words(&folded);
            query_words.len() <= cat_words.len()
                && query_words
                    .iter()
                    .zip(cat_words.iter())
                    .all(|(qw, cw)| cw == qw || cw.starts_with(qw) || one_typo(qw, cw))
        })
        .collect()
}

/// Extension set for one format token in a query (§3.3 rank 4).
/// "word" is a format name (§3.3 lists it beside extensions);
/// jpg/jpeg and docx/doc are one format each. Returns `None` for
/// words that are not a format — including fuzzy near-misses, so
/// format grouping needs an exact format token in the query.
fn format_extensions(token: &str) -> Option<&'static [&'static str]> {
    match token {
        "pdf" => Some(&["pdf"]),
        "jpg" | "jpeg" => Some(&["jpg", "jpeg"]),
        "png" => Some(&["png"]),
        "webp" => Some(&["webp"]),
        "bmp" => Some(&["bmp"]),
        "tiff" => Some(&["tiff"]),
        "heic" => Some(&["heic"]),
        "gif" => Some(&["gif"]),
        "docx" | "doc" | "word" => Some(&["docx", "doc"]),
        "xlsx" | "xls" | "excel" => Some(&["xlsx", "xls"]),
        "pptx" | "ppt" | "powerpoint" => Some(&["pptx", "ppt"]),
        "html" | "htm" => Some(&["html", "htm"]),
        "txt" | "text" => Some(&["txt"]),
        "svg" => Some(&["svg"]),
        _ => None,
    }
}

/// Append a group, taking at most `*remaining` tools from `tools`.
/// Groups that would be empty are skipped, so a category group is
/// omitted entirely when the display cap is already spent. `shown`
/// records every tool id placed, so a tool never appears twice in
/// one palette (same dedupe principle as `empty_query_groups`).
fn push_group(
    groups: &mut Vec<SearchGroup>,
    heading: &'static str,
    tools: Vec<&'static Tool>,
    remaining: &mut usize,
    shown: &mut Vec<&'static str>,
) {
    let take = (*remaining).min(tools.len());
    if take == 0 {
        return;
    }
    let picked: Vec<&'static Tool> = tools.into_iter().take(take).collect();
    for tool in &picked {
        shown.push(tool.id);
    }
    *remaining -= take;
    groups.push(SearchGroup {
        heading,
        tools: picked,
    });
}

/// Grouped palette search for a typed query (ui-spec §3.2–§3.3).
/// An empty query returns no groups — use [`empty_query_groups`]
/// for the empty-query palette (§3.6).
///
/// Group order follows the §3.3 ranks, lowest last:
///
/// 1. Format groups (rank 4): when the query contains a format
///    token and the ranked tools convert in both directions, the
///    results are the two direction groups, "to PDF" first, then
///    "from PDF" (§3.2). Ranked tools that convert in neither
///    direction (e.g. Merge for the query "pdf") are not shown in
///    that case — the palette is presenting the two directions.
///    When only one direction matches, there is no grouping: the
///    plain ranked list is shown instead.
/// 2. Plain ranked results (ranks 1–3 plus the format tier when it
///    does not group): one unheaded group, in the order of
///    [`search_tools_boosted`].
/// 3. Category groups (rank 5, lowest): each matching category as
///    a heading with ALL its tools beneath it, in registry order,
///    minus tools already shown above. A category group only gets
///    the display slots the higher ranks did not spend, so it is
///    omitted when the cap is already full.
///
/// At most `max` tools are returned across all groups (§3.2: at
/// most 8 results shown at once). The full ranked pool is used
/// internally: for "pdf", eight from-PDF name matches outrank every
/// to-PDF tool, so a capped pool would never show both directions.
pub fn search_tools_grouped(
    query: &str,
    max: usize,
    used: &[&str],
    favourites: &[&str],
) -> Vec<SearchGroup> {
    search_tools_grouped_in(query, max, used, favourites, Language::English)
}

/// Grouped palette search for a typed query, with headings in `lang`
/// (M11f). See [`search_tools_grouped`] for the grouping rules.
pub fn search_tools_grouped_in(
    query: &str,
    max: usize,
    used: &[&str],
    favourites: &[&str],
    lang: Language,
) -> Vec<SearchGroup> {
    let folded = fold(query.trim());
    if folded.is_empty() {
        return Vec::new();
    }
    let ranked = search_ranked(query, TOOLS.len(), used, favourites);
    let mut groups: Vec<SearchGroup> = Vec::new();
    let mut remaining = max;
    let mut shown: Vec<&'static str> = Vec::new();

    // Format grouping (§3.2, rank 4): the first format token in the
    // query splits the ranked tools into the two convert directions.
    let query_words = words(&folded);
    let mut format_grouped = false;
    for word in &query_words {
        if let Some(exts) = format_extensions(word) {
            let is_pdf = exts.len() == 1 && exts[0] == "pdf";
            let to_pdf: Vec<&'static Tool> = ranked
                .iter()
                .copied()
                .filter(|t| {
                    t.output_types.contains(&"pdf")
                        && if is_pdf {
                            !t.input_types.contains(&"pdf")
                        } else {
                            t.input_types.iter().any(|e| exts.contains(e))
                        }
                })
                .collect();
            let from_pdf: Vec<&'static Tool> = ranked
                .iter()
                .copied()
                .filter(|t| {
                    t.input_types.contains(&"pdf")
                        && if is_pdf {
                            !t.output_types.contains(&"pdf")
                        } else {
                            t.output_types.iter().any(|e| exts.contains(e))
                        }
                })
                .collect();
            if !to_pdf.is_empty() && !from_pdf.is_empty() {
                format_grouped = true;
                push_group(
                    &mut groups,
                    localized_palette_heading(lang, "to PDF"),
                    to_pdf,
                    &mut remaining,
                    &mut shown,
                );
                push_group(
                    &mut groups,
                    localized_palette_heading(lang, "from PDF"),
                    from_pdf,
                    &mut remaining,
                    &mut shown,
                );
            }
            break;
        }
    }
    if !format_grouped {
        push_group(&mut groups, "", ranked, &mut remaining, &mut shown);
    }
    // Category groups (§3.3 rank 5, lowest).
    for category in matching_categories(&folded) {
        let cat_tools: Vec<&'static Tool> = TOOLS
            .iter()
            .filter(|t| t.category == category && !shown.contains(&t.id))
            .collect();
        push_group(
            &mut groups,
            localized_category(lang, category),
            cat_tools,
            &mut remaining,
            &mut shown,
        );
        if remaining == 0 {
            break;
        }
    }
    groups
}

/// Empty-query palette groups (ui-spec §3.6), in order: Favourites (up
/// to 6, omitted if none), Recently used (up to 6, omitted if none),
/// Most Popular (the fixed six). Unknown ids in the input slices are
/// skipped silently.
///
/// A tool already shown in Favourites is not repeated in Recently used
/// (M7 coordinator decision, recorded in CHANGELOG.md: the spec does
/// not say to dedupe, but showing the same tool twice in one palette
/// is clearly unintended). The Most Popular six stay complete by design
/// (§4.5) even when they overlap the usage groups.
pub fn empty_query_groups(
    favourites: &[&str],
    recently_used: &[&str],
) -> Vec<(&'static str, Vec<&'static Tool>)> {
    empty_query_groups_in(favourites, recently_used, Language::English)
}

/// Empty-query palette groups, with headings in `lang` (M11f).
/// See [`empty_query_groups`] for the grouping rules.
pub fn empty_query_groups_in(
    favourites: &[&str],
    recently_used: &[&str],
    lang: Language,
) -> Vec<(&'static str, Vec<&'static Tool>)> {
    let mut groups: Vec<(&'static str, Vec<&'static Tool>)> = Vec::new();
    let favs: Vec<&'static Tool> = favourites
        .iter()
        .filter_map(|id| tool_by_id(id))
        .take(6)
        .collect();
    if !favs.is_empty() {
        groups.push((localized_palette_heading(lang, "Favourites"), favs.clone()));
    }
    let recents: Vec<&'static Tool> = recently_used
        .iter()
        .filter_map(|id| tool_by_id(id))
        .filter(|t| !favs.iter().any(|f| f.id == t.id))
        .take(6)
        .collect();
    if !recents.is_empty() {
        groups.push((localized_palette_heading(lang, "Recently used"), recents));
    }
    let popular: Vec<&'static Tool> = MOST_POPULAR
        .iter()
        .filter_map(|id| tool_by_id(id))
        .collect();
    groups.push((localized_palette_heading(lang, "Most Popular"), popular));
    groups
}

/// Closest tools for the "Did you mean" row (ui-spec §3.6).
///
/// When a typed query matches nothing — not even fuzzily — the palette
/// still offers up to `max` closest tools. Closeness is the smallest
/// Damerau-Levenshtein distance between any folded query word (length
/// >= 3) and any folded name/keyword/synonym/format word of the tool.
/// Only tools within distance 2 are offered: one typo is already a
/// search hit (§3.4), so this band covers the second typo, and anything
/// farther is not "close". Ranked by (distance, registry order).
/// Returns an empty vec when nothing is close enough — the palette
/// then shows only the no-match statement and the browse button.
pub fn suggest_tools(query: &str, max: usize) -> Vec<&'static Tool> {
    let folded = fold(query.trim());
    let query_words: Vec<&str> = words(&folded)
        .into_iter()
        .filter(|w| w.chars().count() >= 3)
        .collect();
    if query_words.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(usize, usize, &Tool)> = Vec::new();
    for (index, tool) in TOOLS.iter().enumerate() {
        let mut best = usize::MAX;
        let mut consider = |w: &str| {
            for qw in &query_words {
                let d = damerau_levenshtein(
                    &qw.chars().collect::<Vec<_>>(),
                    &w.chars().collect::<Vec<_>>(),
                );
                best = best.min(d);
            }
        };
        for w in words(&fold(tool.name)) {
            consider(w);
        }
        for terms in [
            tool.keywords,
            tool.synonyms,
            tool.input_types,
            tool.output_types,
        ] {
            for t in terms {
                for w in words(&fold(t)) {
                    consider(w);
                }
            }
        }
        if best <= 2 {
            scored.push((best, index, tool));
        }
    }
    scored.sort_by_key(|(d, index, _)| (*d, *index));
    scored
        .into_iter()
        .map(|(_, _, tool)| tool)
        .take(max)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids<'a>(tools: &[&'a Tool]) -> Vec<&'a str> {
        tools.iter().map(|t| t.id).collect()
    }

    /// M11d: every tool carries a non-blank icon glyph (never an
    /// emoji). The glyph is data only — the UI renders the
    /// two-letter abbreviation because the bundled font has no
    /// geometric glyphs (see the `glyph` field docs).
    #[test]
    fn every_tool_has_a_glyph() {
        assert_eq!(TOOLS.len(), 49);
        for tool in TOOLS {
            assert!(
                tool.glyph != ' ' && tool.glyph != '\0',
                "{} must have a glyph",
                tool.id
            );
            assert!(
                !tool.glyph.is_ascii() || tool.glyph.is_ascii_alphabetic(),
                "{} glyph must not be ASCII punctuation, got {:?}",
                tool.id,
                tool.glyph
            );
        }
    }

    /// Expected category for every registry entry, from ui-spec §2.7.
    const EXPECTED_CATEGORIES: &[(&str, &str)] = &[
        ("T-ORG-01", "Organize Pages"),
        ("T-CMP-01", "Optimize & Repair"),
        ("T-CMP-02", "Optimize & Repair"),
        ("T-CMP-03", "Optimize & Repair"),
        ("T-CMP-04", "Optimize & Repair"),
        ("T-CMP-05", "Optimize & Repair"),
        ("T-CMP-06", "Optimize & Repair"),
        ("T-CMP-07", "Optimize & Repair"),
        ("T-ORG-02", "Organize Pages"),
        ("T-CFP-07", "Convert from PDF"),
        ("T-C2P-04", "Convert to PDF"),
        ("T-EDT-01", "Edit & Annotate"),
        ("T-C2P-01", "Convert to PDF"),
        ("T-EDT-07", "Edit & Annotate"),
        ("T-ORG-09", "Organize Pages"),
        ("T-CFP-01", "Convert from PDF"),
        ("T-CFP-12", "Convert from PDF"),
        ("T-OCR-01", "Optimize & Repair"),
        ("T-ORG-03", "Organize Pages"),
        ("T-ORG-04", "Organize Pages"),
        ("T-SEC-01", "Secure & Share"),
        ("T-SEC-02", "Secure & Share"),
        ("T-C2P-11", "Convert to PDF"),
        ("T-CFP-02", "Convert from PDF"),
        ("T-CFP-03", "Convert from PDF"),
        ("T-CFP-04", "Convert from PDF"),
        ("T-CFP-05", "Convert from PDF"),
        ("T-CFP-06", "Convert from PDF"),
        ("T-EDT-04", "Edit & Annotate"),
        ("T-ORG-25", "Organize Pages"),
        ("T-ORG-06", "Organize Pages"),
        ("T-ORG-05", "Organize Pages"),
        ("T-EDT-03", "Edit & Annotate"),
        ("T-EDT-06", "Edit & Annotate"),
        ("T-CFP-08", "Convert from PDF"),
        ("T-CFP-16", "Convert from PDF"),
        ("T-C2P-02", "Convert to PDF"),
        ("T-C2P-03", "Convert to PDF"),
        ("T-CMP-08", "Optimize & Repair"),
        ("T-C2P-34", "Convert to PDF"),
        ("T-SEC-11", "Secure & Share"),
        ("T-SEC-08", "Secure & Share"),
        ("T-SEC-09", "Secure & Share"),
        ("T-CMP-13", "Optimize & Repair"),
        ("T-VEW-02", "Organize Pages"),
        ("T-C2P-35", "Convert to PDF"),
        ("T-ORG-07", "Organize Pages"),
        ("T-ORG-08", "Organize Pages"),
        ("T-ORG-11", "Organize Pages"),
    ];

    #[test]
    fn registry_definition_of_done() {
        // §3.7: every entry has all fields filled, >= 3 synonyms, a
        // task sentence in plain task language, and a §2.7 category.
        assert_eq!(TOOLS.len(), EXPECTED_CATEGORIES.len());
        for tool in TOOLS {
            assert!(!tool.id.is_empty(), "empty id");
            assert!(!tool.name.is_empty(), "{}: empty name", tool.id);
            assert!(
                CATEGORIES.contains(&tool.category),
                "{}: unknown category {:?}",
                tool.id,
                tool.category
            );
            assert!(!tool.one_line.is_empty(), "{}: empty one_line", tool.id);
            assert!(
                !tool.task_sentence.is_empty(),
                "{}: empty task_sentence",
                tool.id
            );
            assert!(
                tool.task_sentence != tool.name,
                "{}: task_sentence restates the name",
                tool.id
            );
            assert!(
                !tool.task_sentence.starts_with(tool.name),
                "{}: task_sentence starts with the name",
                tool.id
            );
            assert!(!tool.keywords.is_empty(), "{}: empty keywords", tool.id);
            assert!(
                tool.synonyms.len() >= 3,
                "{}: only {} synonyms",
                tool.id,
                tool.synonyms.len()
            );
            assert!(
                !tool.input_types.is_empty(),
                "{}: empty input_types",
                tool.id
            );
            assert!(
                !tool.output_types.is_empty(),
                "{}: empty output_types",
                tool.id
            );
            assert!(!tool.run_label.is_empty(), "{}: empty run_label", tool.id);
            assert!(tool.min_files >= 1, "{}: min_files < 1", tool.id);
            if let Some(max) = tool.max_files {
                assert!(max >= tool.min_files, "{}: max < min", tool.id);
            }
        }
        // §2.7 mapping table, checked for every entry.
        for (id, category) in EXPECTED_CATEGORIES {
            let tool = tool_by_id(id).unwrap_or_else(|| panic!("missing tool {id}"));
            assert_eq!(
                tool.category, *category,
                "{id}: category {:?} != §2.7 {:?}",
                tool.category, category
            );
        }
        // No duplicate ids.
        let mut seen: Vec<&str> = Vec::new();
        for tool in TOOLS {
            assert!(!seen.contains(&tool.id), "duplicate id {}", tool.id);
            seen.push(tool.id);
        }
    }

    #[test]
    fn mvp_entries_file_rules() {
        // Single-input tools take exactly one file; Merge takes >= 2
        // with no upper limit; Images to PDF takes >= 1, unlimited.
        let merge = tool_by_id("T-ORG-01").unwrap();
        assert_eq!(merge.min_files, 2);
        assert_eq!(merge.max_files, None);
        let images = tool_by_id("T-C2P-11").unwrap();
        assert_eq!(images.min_files, 1);
        assert_eq!(images.max_files, None);
        // Multi-file Organize (T-ORG-03, one or more PDFs) and the
        // Rotate batch (T-ORG-09, one output per input) are unlimited
        // since M9; T-ORG-04 stays single-file (spec §T-ORG-04).
        let multi_org = tool_by_id("T-ORG-03").unwrap();
        assert_eq!(multi_org.min_files, 1);
        assert_eq!(multi_org.max_files, None);
        let rotate = tool_by_id("T-ORG-09").unwrap();
        assert_eq!(rotate.min_files, 1);
        assert_eq!(rotate.max_files, None);
        for id in [
            "T-ORG-04", "T-SEC-01", "T-SEC-02", "T-CFP-02", "T-CFP-03", "T-CFP-04", "T-CFP-05",
            "T-CFP-06", "T-CFP-08", "T-CFP-16", "T-CMP-08",
        ] {
            let tool = tool_by_id(id).unwrap();
            assert_eq!(tool.min_files, 1, "{id}: min_files");
            assert_eq!(tool.max_files, Some(1), "{id}: max_files");
        }
        // Format types from the spec purpose.
        assert_eq!(tool_by_id("T-C2P-11").unwrap().output_types, &["pdf"]);
        assert!(tool_by_id("T-C2P-11").unwrap().input_types.contains(&"jpg"));
        assert_eq!(tool_by_id("T-CFP-02").unwrap().output_types, &["png"]);
        assert_eq!(tool_by_id("T-CFP-03").unwrap().output_types, &["webp"]);
        assert_eq!(tool_by_id("T-CFP-04").unwrap().output_types, &["bmp"]);
        assert_eq!(tool_by_id("T-CFP-05").unwrap().output_types, &["tiff"]);
        assert_eq!(tool_by_id("T-CFP-06").unwrap().output_types, &["svg"]);
        assert_eq!(tool_by_id("T-CFP-07").unwrap().output_types, &["docx"]);
        assert_eq!(
            tool_by_id("T-C2P-01").unwrap().input_types,
            &["docx", "doc"]
        );
        // M20: the new Office / PDF/A / HTML types.
        assert_eq!(tool_by_id("T-CFP-08").unwrap().output_types, &["xlsx"]);
        assert_eq!(
            tool_by_id("T-CFP-16").unwrap().output_types,
            &["pptx"]
        );
        assert_eq!(
            tool_by_id("T-C2P-02").unwrap().input_types,
            &["xlsx", "xls"]
        );
        assert_eq!(
            tool_by_id("T-C2P-03").unwrap().input_types,
            &["pptx", "ppt"]
        );
        assert_eq!(tool_by_id("T-CMP-08").unwrap().output_types, &["pdf"]);
        assert_eq!(
            tool_by_id("T-C2P-34").unwrap().input_types,
            &["html", "htm"]
        );
        // M20: format tokens cover the new types, and the new
        // format names resolve to the same extension sets.
        assert_eq!(format_extensions("xlsx"), format_extensions("excel"));
        assert_eq!(format_extensions("pptx"), format_extensions("powerpoint"));
        assert_eq!(format_extensions("html"), format_extensions("htm"));
    }

    #[test]
    fn vietnamese_search_keys_present() {
        // §3.7: keywords AND synonyms must include the common Vietnamese
        // words for each job. Spot-check the required examples.
        let has_vi = |tool: &Tool, word: &str| {
            let folded = fold(word);
            tool.keywords.iter().any(|k| fold(k) == folded)
                || tool.synonyms.iter().any(|s| fold(s).contains(&folded))
        };
        let merge = tool_by_id("T-ORG-01").unwrap();
        for w in ["gop", "ghep", "tron", "hop nhat"] {
            assert!(has_vi(merge, w), "Merge missing Vietnamese key {w}");
        }
        let split = tool_by_id("T-ORG-02").unwrap();
        for w in ["tach", "cat", "chia"] {
            assert!(has_vi(split, w), "Split missing Vietnamese key {w}");
        }
        let compress = tool_by_id("T-CMP-01").unwrap();
        for w in ["nen", "giam dung luong"] {
            assert!(has_vi(compress, w), "Compress missing Vietnamese key {w}");
        }
        let rotate = tool_by_id("T-ORG-09").unwrap();
        assert!(has_vi(rotate, "xoay"), "Rotate missing Vietnamese key xoay");
        let protect = tool_by_id("T-SEC-01").unwrap();
        for w in ["khoa", "mat khau"] {
            assert!(has_vi(protect, w), "Protect missing Vietnamese key {w}");
        }
        let unlock = tool_by_id("T-SEC-02").unwrap();
        assert!(
            has_vi(unlock, "mo khoa"),
            "Unlock missing Vietnamese key mo khoa"
        );
        let ocr = tool_by_id("T-OCR-01").unwrap();
        for w in ["quet", "nhan dang chu"] {
            assert!(has_vi(ocr, w), "OCR missing Vietnamese key {w}");
        }
    }

    #[test]
    fn search_tiers_and_synonyms() {
        // "merg" is a name prefix: Merge ranks first.
        let results = search_tools("merg", 8);
        assert_eq!(results[0].id, "T-ORG-01");
        // Synonym "combine" finds Merge.
        assert!(
            search_tools("combine", 8)
                .iter()
                .any(|t| t.id == "T-ORG-01"),
            "synonym 'combine' did not find Merge"
        );
        // Vietnamese query without diacritics finds Merge.
        assert!(
            search_tools("gop", 8).iter().any(|t| t.id == "T-ORG-01"),
            "'gop' did not find Merge"
        );
        // Same query with diacritics also finds Merge (§3.4 both ways).
        assert!(
            search_tools("gộp", 8).iter().any(|t| t.id == "T-ORG-01"),
            "'gộp' did not find Merge"
        );
        // One typo ("mrege" = transposed "merge") still finds Merge.
        assert!(
            search_tools("mrege", 8).iter().any(|t| t.id == "T-ORG-01"),
            "typo 'mrege' did not find Merge"
        );
        // …but a fuzzy match never outranks an exact match (§3.4).
        let merge = tool_by_id("T-ORG-01").unwrap();
        let exact = match_tier(merge, "merge").unwrap();
        let fuzzy = match_tier(merge, "mrege").unwrap();
        assert!(
            fuzzy > exact,
            "fuzzy tier {fuzzy} not below exact tier {exact}"
        );
        assert_eq!(search_tools("merge", 8)[0].id, "T-ORG-01");
    }

    #[test]
    fn search_diacritic_fold() {
        assert_eq!(fold("gộp"), "gop");
        assert_eq!(fold("HỢP NHẤT"), "hop nhat");
        assert_eq!(fold("mở khóa"), "mo khoa");
        assert_eq!(fold("quét"), "quet");
    }

    #[test]
    fn empty_query_returns_most_popular_in_order() {
        let results = search_tools("", 8);
        assert_eq!(ids(&results), MOST_POPULAR);
        let results = search_tools("   ", 8);
        assert_eq!(ids(&results), MOST_POPULAR);
    }

    #[test]
    fn boosted_search_used_above_unused_same_tier() {
        // Query "pdf": Split and Merge both match the name (tier 1).
        // With Split marked used, it must rank above unused Merge.
        // (max 22: nine tools match the name prefix at tier 0, so a
        // small max would cut the tier-1 tools off entirely.)
        let results = search_tools_boosted("pdf", 22, &["T-ORG-02"], &[]);
        let pos = |id: &str| results.iter().position(|t| t.id == id).unwrap();
        assert!(
            pos("T-ORG-02") < pos("T-ORG-01"),
            "used Split did not outrank unused Merge: {:?}",
            ids(&results)
        );
        // A favourited tool ranks above a merely-used one, same tier.
        let results = search_tools_boosted("pdf", 22, &["T-ORG-02"], &["T-ORG-01"]);
        let pos = |id: &str| results.iter().position(|t| t.id == id).unwrap();
        assert!(
            pos("T-ORG-01") < pos("T-ORG-02"),
            "favourited Merge did not outrank used Split: {:?}",
            ids(&results)
        );
        // Boost never hides a better text match: a tier-0 name-prefix
        // match for an unused tool still outranks a tier-1 used tool.
        let results = search_tools_boosted("pdf to", 8, &["T-ORG-02"], &[]);
        assert_eq!(results[0].id, "T-CFP-07");
    }

    #[test]
    fn empty_query_groups_ordering_and_omission() {
        // No favourites / no recents: only Most Popular.
        let groups = empty_query_groups(&[], &[]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].0, "Most Popular");
        assert_eq!(ids(&groups[0].1), MOST_POPULAR);
        // Both present: Favourites, Recently used, Most Popular.
        let groups = empty_query_groups(&["T-SEC-01"], &["T-ORG-02"]);
        assert_eq!(
            groups.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
            vec!["Favourites", "Recently used", "Most Popular"]
        );
        assert_eq!(ids(&groups[0].1), vec!["T-SEC-01"]);
        assert_eq!(ids(&groups[1].1), vec!["T-ORG-02"]);
        assert_eq!(ids(&groups[2].1), MOST_POPULAR);
        // Unknown ids are skipped silently; groups with nothing are omitted.
        let groups = empty_query_groups(&["T-NOPE-99"], &["T-ORG-02", "T-NOPE-99"]);
        assert_eq!(
            groups.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
            vec!["Recently used", "Most Popular"]
        );
        assert_eq!(ids(&groups[0].1), vec!["T-ORG-02"]);
        // Caps at 6 per group.
        let many = [
            "T-ORG-01", "T-CMP-01", "T-ORG-02", "T-CFP-07", "T-C2P-04", "T-EDT-01", "T-C2P-01",
        ];
        let groups = empty_query_groups(&many, &[]);
        assert_eq!(groups[0].1.len(), 6);
        // Dedupe (M7 coordinator decision): a tool in both Favourites
        // and Recently used shows once, in Favourites.
        let groups = empty_query_groups(&["T-ORG-01"], &["T-ORG-01", "T-ORG-02"]);
        assert_eq!(
            groups.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
            vec!["Favourites", "Recently used", "Most Popular"]
        );
        assert_eq!(ids(&groups[0].1), vec!["T-ORG-01"]);
        assert_eq!(ids(&groups[1].1), vec!["T-ORG-02"]);
    }

    #[test]
    fn grouped_category_search_exact_prefix_typo() {
        // Exact category name: the group lists the whole category,
        // in registry order, minus the tools already in the plain
        // ranked group (PDF Multi Tool, Duplicate & Organize).
        let groups = search_tools_grouped("organize pages", 8, &[], &[]);
        let cat = groups
            .iter()
            .find(|g| g.heading == "Organize Pages")
            .expect("Organize Pages group missing");
        assert_eq!(
            ids(&cat.tools),
            vec![
                "T-ORG-01", "T-ORG-02", "T-ORG-09", "T-ORG-25", "T-ORG-06", "T-ORG-05"
            ]
        );
        // Prefix of the name.
        let groups = search_tools_grouped("organize", 8, &[], &[]);
        let cat = groups
            .iter()
            .find(|g| g.heading == "Organize Pages")
            .expect("prefix 'organize' should name the category");
        assert_eq!(
            ids(&cat.tools),
            vec![
                "T-ORG-01", "T-ORG-02", "T-ORG-09", "T-ORG-25", "T-ORG-06", "T-ORG-05"
            ]
        );
        // One typo in a word of the name.
        for query in ["organize pagse", "orgnize pages"] {
            let groups = search_tools_grouped(query, 8, &[], &[]);
            assert!(
                groups.iter().any(|g| g.heading == "Organize Pages"),
                "typo query {query:?} should still name the category"
            );
        }
    }

    #[test]
    fn grouped_category_ranks_below_tool_matches() {
        // §3.3 rank 5 is lowest: plain tool matches first, the
        // category group last — and no tool appears twice.
        let groups = search_tools_grouped("organize", 8, &[], &[]);
        assert_eq!(groups[0].heading, "");
        assert_eq!(ids(&groups[0].tools), vec!["T-ORG-04", "T-ORG-03"]);
        assert_eq!(groups.last().unwrap().heading, "Organize Pages");
        let all: Vec<&str> = groups
            .iter()
            .flat_map(|g| g.tools.iter().map(|t| t.id))
            .collect();
        let mut dedup = all.clone();
        dedup.sort();
        dedup.dedup();
        assert_eq!(all.len(), dedup.len(), "tool shown twice: {all:?}");
        // A query that matches no tool directly still surfaces the
        // category: "optimize" names Optimize & Repair. The group is
        // capped by the max=8 budget, so T-CMP-08 (9th in registry
        // order, after M24 added T-CMP-07) is cut off here — the full
        // category holds 10 tools.
        let groups = search_tools_grouped("optimize", 8, &[], &[]);
        let cat = groups
            .iter()
            .find(|g| g.heading == "Optimize & Repair")
            .expect("Optimize & Repair group missing");
        assert_eq!(
            ids(&cat.tools),
            vec![
                "T-CMP-01", "T-CMP-02", "T-CMP-03", "T-CMP-04", "T-CMP-05", "T-CMP-06", "T-CMP-07",
                "T-OCR-01",
            ]
        );
    }

    #[test]
    fn grouped_no_category_without_category_match() {
        // A plain tool query names no category.
        let groups = search_tools_grouped("merge", 8, &[], &[]);
        assert!(
            groups.iter().all(|g| !CATEGORIES.contains(&g.heading)),
            "unexpected category group: {groups:?}"
        );
        // A lone later word of a name is not the name (§3.3 rank 5
        // is about typing a category name, not a word inside one).
        for query in ["pages", "pdf", "to"] {
            let groups = search_tools_grouped(query, 8, &[], &[]);
            assert!(
                groups.iter().all(|g| !CATEGORIES.contains(&g.heading)),
                "query {query:?} must not name a category: {groups:?}"
            );
        }
        // "convert" names both Convert categories — but the plain
        // ranked results spend all 8 display slots first, so both
        // groups are omitted (rank 5, lowest, cap spent).
        assert_eq!(matching_categories("convert").len(), 2);
        let groups = search_tools_grouped("convert", 8, &[], &[]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].heading, "");
        assert_eq!(groups[0].tools.len(), 8);
    }

    #[test]
    fn grouped_format_query_both_directions() {
        // "jpg": to-PDF group first, then from-PDF (§3.2).
        let groups = search_tools_grouped("jpg", 8, &[], &[]);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].heading, "to PDF");
        assert_eq!(
            ids(&groups[0].tools),
            vec!["T-C2P-04", "T-C2P-11", "T-C2P-35"]
        );
        assert_eq!(groups[1].heading, "from PDF");
        assert_eq!(ids(&groups[1].tools), vec!["T-CFP-01"]);
        // "word" is a format name (§3.3): docx in both directions.
        let groups = search_tools_grouped("word", 8, &[], &[]);
        assert_eq!(groups.len(), 2);
        assert_eq!(ids(&groups[0].tools), vec!["T-C2P-01"]);
        assert_eq!(ids(&groups[1].tools), vec!["T-CFP-07"]);
        // "pdf": the name matches in both directions, but grouping
        // still shows both within the 8-result cap (M21: seven to-PDF
        // tools now outrank the from-PDF ones, so from-PDF shows 1).
        let groups = search_tools_grouped("pdf", 8, &[], &[]);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].heading, "to PDF");
        assert_eq!(
            ids(&groups[0].tools),
            vec![
                "T-C2P-04", "T-C2P-01", "T-C2P-11", "T-C2P-02", "T-C2P-03", "T-C2P-34", "T-C2P-35"
            ]
        );
        assert_eq!(groups[1].heading, "from PDF");
        assert_eq!(ids(&groups[1].tools), vec!["T-CFP-07"]);
        let total: usize = groups.iter().map(|g| g.tools.len()).sum();
        assert_eq!(total, 8);
    }

    #[test]
    fn grouped_format_single_direction_no_grouping() {
        // "svg" converts in one direction only: no headings, just
        // the plain ranked list.
        let groups = search_tools_grouped("svg", 8, &[], &[]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].heading, "");
        assert_eq!(ids(&groups[0].tools), vec!["T-CFP-06"]);
        // Empty query: no groups here (empty_query_groups owns §3.6).
        assert!(search_tools_grouped("", 8, &[], &[]).is_empty());
        assert!(search_tools_grouped("   ", 8, &[], &[]).is_empty());
    }

    #[test]
    fn format_extensions_cover_registry_types() {
        // Drift guard: every file type the registry knows must be a
        // recognised format token, or format grouping silently
        // stops working for it.
        for tool in TOOLS {
            for ty in tool.input_types.iter().chain(tool.output_types.iter()) {
                assert!(
                    format_extensions(ty).is_some(),
                    "format {ty} (tool {}) not recognised",
                    tool.id
                );
            }
        }
        // Aliases resolve to the same set.
        assert_eq!(format_extensions("jpg"), format_extensions("jpeg"));
        assert_eq!(format_extensions("word"), format_extensions("docx"));
        assert_eq!(format_extensions("text"), format_extensions("txt"));
        // A fuzzy near-miss is not a format token (grouping needs
        // an exact token).
        assert_eq!(format_extensions("jgp"), None);
    }

    #[test]
    fn suggest_tools_two_typo_band() {
        // Two typos away from "merge": the search itself finds nothing
        // (one-typo tolerance only), but the suggestion band does.
        assert!(search_tools("mrgee", 8).is_empty());
        let got = suggest_tools("mrgee", 3);
        assert_eq!(ids(&got), vec!["T-ORG-01"]);
        // One typo is a search hit, so suggestions are not needed —
        // but the function still returns the tool (callers only use
        // it when search is empty).
        assert_eq!(ids(&suggest_tools("mrege", 3)), vec!["T-ORG-01"]);
        // Gibberish: nothing within distance 2 of any tool word.
        assert!(suggest_tools("zxqv", 3).is_empty());
        // Short queries never produce suggestions (noise guard).
        assert!(suggest_tools("pd", 3).is_empty());
        // Sanity: "gop" (Vietnamese key for Merge) is a search hit,
        // so suggestions are not needed for it.
        assert!(search_tools("gop", 8).iter().any(|t| t.id == "T-ORG-01"));
    }

    /// M11f: every tool renders a complete, non-empty localised name /
    /// one-line / task sentence / run label in every language, and the
    /// English rendering is exactly the registry row.
    #[test]
    fn localized_tool_text_complete() {
        use crate::i18n::Language;
        for tool in TOOLS {
            for lang in [Language::English, Language::Arabic, Language::German] {
                assert_eq!(
                    localized_name(lang, tool),
                    tool_text_in(lang, tool.id).unwrap().name
                );
                assert_eq!(
                    localized_one_line(lang, tool),
                    tool_text_in(lang, tool.id).unwrap().one_line
                );
                assert_eq!(
                    localized_task_sentence(lang, tool),
                    tool_text_in(lang, tool.id).unwrap().task_sentence
                );
                assert_eq!(
                    localized_run_label(lang, tool),
                    tool_text_in(lang, tool.id).unwrap().run_label
                );
            }
            assert_eq!(localized_name(Language::English, tool), tool.name);
            assert_eq!(localized_one_line(Language::English, tool), tool.one_line);
            assert_eq!(
                localized_task_sentence(Language::English, tool),
                tool.task_sentence
            );
            assert_eq!(localized_run_label(Language::English, tool), tool.run_label);
            // Arabic and German names are real translations, not the
            // English name copied over.
            assert_ne!(
                localized_name(Language::Arabic, tool),
                tool.name,
                "{}: Arabic name is still English",
                tool.id
            );
            assert_ne!(
                localized_name(Language::German, tool),
                tool.name,
                "{}: German name is still English",
                tool.id
            );
        }
        assert!(tool_text_in(Language::English, "T-XXX-99").is_none());
    }

    /// M11f: palette headings localise; the English `_in` variants
    /// return exactly what the old functions returned.
    #[test]
    fn localized_palette_headings() {
        use crate::i18n::Language;
        // Format grouping ("pdf" matches both directions): headings
        // are translated, tools identical to the English call.
        let en = search_tools_grouped("pdf", 8, &[], &[]);
        let ar = search_tools_grouped_in("pdf", 8, &[], &[], Language::Arabic);
        let de = search_tools_grouped_in("pdf", 8, &[], &[], Language::German);
        assert_eq!(en.len(), ar.len());
        assert_eq!(en.len(), de.len());
        for (group_en, group_ar, group_de) in en
            .iter()
            .zip(ar.iter())
            .zip(de.iter())
            .map(|((a, b), c)| (a, b, c))
        {
            assert_eq!(ids(&group_en.tools), ids(&group_ar.tools));
            assert_eq!(ids(&group_en.tools), ids(&group_de.tools));
        }
        assert_eq!(ar[0].heading, "إلى PDF");
        assert_eq!(ar[1].heading, "من PDF");
        assert_eq!(de[0].heading, "in PDF");
        assert_eq!(de[1].heading, "aus PDF");
        // Category group heading localises too: "organize" matches
        // the "Organize Pages" category, and the plain group leaves
        // slots for the category group (its unshown tools).
        let ar_cat = search_tools_grouped_in("organize", 8, &[], &[], Language::Arabic);
        let cat_headings: Vec<&str> = ar_cat
            .iter()
            .map(|g| g.heading)
            .filter(|h| !h.is_empty())
            .collect();
        assert!(
            cat_headings.contains(&"تنظيم الصفحات"),
            "headings: {cat_headings:?}"
        );
        // Empty-query groups: same tools, translated headings.
        let en_empty = empty_query_groups(&["T-ORG-01"], &["T-CMP-01"]);
        let ar_empty = empty_query_groups_in(&["T-ORG-01"], &["T-CMP-01"], Language::Arabic);
        assert_eq!(en_empty.len(), ar_empty.len());
        for ((heading_en, tools_en), (heading_ar, tools_ar)) in en_empty.iter().zip(ar_empty.iter())
        {
            assert_eq!(ids(tools_en), ids(tools_ar));
            assert_ne!(
                heading_en, heading_ar,
                "heading {heading_en} not translated"
            );
        }
        assert_eq!(ar_empty[0].0, "المفضلة");
        assert_eq!(ar_empty[1].0, "المستخدمة مؤخراً");
        assert_eq!(ar_empty[2].0, "الأكثر استخداماً");
        // Unknown category/heading falls back to the English input.
        assert_eq!(
            localized_category(Language::Arabic, "No Such Category"),
            "No Such Category"
        );
        assert_eq!(
            localized_palette_heading(Language::German, "No Such Heading"),
            "No Such Heading"
        );
    }
}
