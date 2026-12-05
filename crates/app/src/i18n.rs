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

//! Interface language for the spike-C RTL verification
//! (architecture-spec §6.4, ui-spec §8).
//!
//! SPIKE SCOPE: three languages only — English (the spec default),
//! Arabic (the RTL case) and German (the long-string case). The full
//! 12-language catalogue is Phase 1 work; the other nine languages are
//! not in this module at all.
//!
//! CLEAN-ROOM NOTE: every Arabic and German string below was composed
//! fresh for this spike, as test data for this application. No string
//! was copied from any existing application's locale files. The
//! English strings repeat the prototype's own wording (spike E).
//!
//! What this module does NOT do (recorded as manual work / gaps — see
//! docs/spike-c-egui-rtl.md): it localises only the strings rendered on
//! the Home screen and the Merge tool page. The command palette, the
//! category-list tool buttons (all 12 registry tools), stub notices,
//! and the other 11 tool pages stay in English in this spike.

use std::sync::Arc;

/// Interface language (spike scope: 3 of the spec's 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    Arabic,
    German,
}

impl Language {
    /// Right-to-left interface direction (arch §6.4, ui-spec §8.3).
    pub fn is_rtl(self) -> bool {
        matches!(self, Language::Arabic)
    }

    /// BCP-47-ish code used by the `--lang` dev flag.
    pub fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Arabic => "ar",
            Language::German => "de",
        }
    }

    /// Native name, as the switcher must show it (ui-spec §8.1).
    pub fn native_name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::Arabic => "العربية",
            Language::German => "Deutsch",
        }
    }

    /// Short button label for the top-bar language control.
    pub fn button_label(self) -> &'static str {
        match self {
            Language::English => "EN",
            Language::Arabic => "AR",
            Language::German => "DE",
        }
    }

    /// Next language when cycling the spike's top-bar button.
    /// Test scaffolding only — Phase 1 gets a real switcher (§8.1).
    pub fn next(self) -> Language {
        match self {
            Language::English => Language::Arabic,
            Language::Arabic => Language::German,
            Language::German => Language::English,
        }
    }

    /// Parse the `--lang` dev flag (`en` / `ar` / `de`).
    pub fn from_flag(s: &str) -> Option<Language> {
        match s {
            "en" => Some(Language::English),
            "ar" => Some(Language::Arabic),
            "de" => Some(Language::German),
            _ => None,
        }
    }
}

/// All localised strings rendered on Home + the Merge tool page.
pub struct Strings {
    pub search_hint: &'static str,
    pub settings: &'static str,
    pub drop_heading: &'static str,
    pub drop_sub: &'static str,
    pub browse_files: &'static str,
    /// (chip label, tool id) — the six fixed task chips (ui-spec §4.3).
    pub chips: [(&'static str, &'static str); 6],
    pub popular_heading: &'static str,
    /// (name, one-line) for the six Most Popular tools, in the fixed
    /// order of ui-spec §4.5.
    pub popular: [(&'static str, &'static str); 6],
    pub browse_heading: &'static str,
    /// Category names in the order of ui-spec §2.2.
    pub categories: [&'static str; 6],
    pub back_home: &'static str,
    pub favourite: &'static str,
    pub favourite_starred: &'static str,
    pub search_hint_short: &'static str,
    pub step1_heading: &'static str,
    pub tool_drop_label: &'static str,
    pub add_more_files: &'static str,
    pub options_heading: &'static str,
    pub merge_blank: &'static str,
    pub merge_blank_expl: &'static str,
    pub compress_smaller: &'static str,
    pub compress_smaller_expl: &'static str,
    pub no_options: &'static str,
    pub output_name_label: &'static str,
    pub output_folder_label: &'static str,
    pub run_merge: &'static str,
    pub cancel: &'static str,
    pub result_heading: &'static str,
    pub open: &'static str,
    pub show_in_folder: &'static str,
    pub save_as: &'static str,
    pub continue_with: &'static str,
}

const EN: Strings = Strings {
    search_hint: "Search tools…  (Ctrl+K)",
    settings: "Settings",
    drop_heading: "Drop PDF files here",
    drop_sub: "or browse for them — images and office documents work too.",
    browse_files: "Browse files…",
    chips: [
        ("Combine PDFs into one", "T-ORG-01"),
        ("Make a PDF smaller", "T-CMP-01"),
        ("Turn a PDF into Word", "T-CFP-07"),
        ("Turn Word into a PDF", "T-C2P-01"),
        ("Sign a PDF", "T-EDT-07"),
        ("Split a PDF into pages", "T-ORG-02"),
    ],
    popular_heading: "Most Popular",
    popular: [
        ("Merge PDF", "Combine several PDFs into one document, in the order you choose."),
        ("Compress PDF", "Make a PDF smaller so it is easier to send or store."),
        ("Split PDF", "Split one PDF into separate pages or page ranges."),
        ("PDF to Word", "Turn a PDF into an editable Word document."),
        ("JPG to PDF", "Turn JPG images into a PDF document."),
        ("Edit PDF", "Open a PDF to read it and mark it up."),
    ],
    browse_heading: "Browse by category",
    categories: [
        "Organize Pages",
        "Convert to PDF",
        "Convert from PDF",
        "Edit & Annotate",
        "Optimize & Repair",
        "Secure & Share",
    ],
    back_home: "< Back to Home",
    favourite: "Favourite",
    favourite_starred: "* Favourite",
    search_hint_short: "Ctrl+K to search",
    step1_heading: "Step 1 — Add files",
    tool_drop_label: "Drop files here, or choose them from your computer.",
    add_more_files: "Add more files",
    options_heading: "Options",
    merge_blank: "Insert a blank page between documents",
    merge_blank_expl: "Keeps each original document visually separate in the merged file.",
    compress_smaller: "Prefer a smaller file over quality",
    compress_smaller_expl: "A stronger squeeze: smaller output, visibly lower quality.",
    no_options: "This tool has no extra options in the prototype — the defaults already give a good result.",
    output_name_label: "Output file name",
    output_folder_label: "Output folder: same folder as the input.",
    run_merge: "Merge PDFs",
    cancel: "Cancel",
    result_heading: "Done — your file is ready",
    open: "Open",
    show_in_folder: "Show in folder",
    save_as: "Save as…",
    continue_with: "Continue with:",
};

const AR: Strings = Strings {
    search_hint: "ابحث عن أداة… (Ctrl+K)",
    settings: "الإعدادات",
    drop_heading: "أسقط ملفات PDF هنا",
    drop_sub: "أو تصفّح ملفاتك — الصور ومستندات أوفيس تعمل أيضاً.",
    browse_files: "تصفح الملفات…",
    chips: [
        ("ادمج ملفات PDF في ملف واحد", "T-ORG-01"),
        ("اجعل ملف PDF أصغر", "T-CMP-01"),
        ("حوّل PDF إلى Word", "T-CFP-07"),
        ("حوّل Word إلى PDF", "T-C2P-01"),
        ("وقّع ملف PDF", "T-EDT-07"),
        ("قسّم ملف PDF إلى صفحات", "T-ORG-02"),
    ],
    popular_heading: "الأكثر استخداماً",
    popular: [
        ("دمج PDF", "اجمع عدة ملفات PDF في مستند واحد بالترتيب الذي تختاره."),
        ("ضغط PDF", "اجعل ملف PDF أصغر ليسهل إرساله أو تخزينه."),
        ("تقسيم PDF", "قسّم ملف PDF واحداً إلى صفحات أو نطاقات منفصلة."),
        ("PDF إلى Word", "حوّل ملف PDF إلى مستند Word قابل للتحرير."),
        ("JPG إلى PDF", "حوّل صور JPG إلى مستند PDF."),
        ("تحرير PDF", "افتح ملف PDF لقراءته وإضافة ملاحظات إليه."),
    ],
    browse_heading: "التصفح حسب الفئة",
    categories: [
        "تنظيم الصفحات",
        "التحويل إلى PDF",
        "التحويل من PDF",
        "التحرير والتعليق",
        "التحسين والإصلاح",
        "الأمان والمشاركة",
    ],
    // Directional icon mirrored per ui-spec §8.3: ">" instead of "<".
    back_home: "العودة إلى الرئيسية >",
    favourite: "مفضلة",
    favourite_starred: "* مفضلة",
    search_hint_short: "Ctrl+K للبحث",
    step1_heading: "الخطوة 1 — إضافة الملفات",
    tool_drop_label: "أسقط الملفات هنا أو اخترها من جهازك.",
    add_more_files: "إضافة المزيد من الملفات",
    options_heading: "الخيارات",
    merge_blank: "أدرج صفحة فارغة بين المستندات",
    merge_blank_expl: "يبقي كل مستند أصلي منفصلاً بصرياً في الملف المدمج.",
    compress_smaller: "فضّل ملفاً أصغر على الجودة",
    compress_smaller_expl: "ضغط أقوى: ملف أصغر بجودة أقل وضوحاً.",
    no_options: "لا خيارات إضافية لهذه الأداة في النموذج — الإعدادات الافتراضية تعطي نتيجة جيدة.",
    output_name_label: "اسم ملف الإخراج",
    output_folder_label: "مجلد الإخراج: نفس مجلد الإدخال.",
    run_merge: "دمج ملفات PDF",
    cancel: "إلغاء",
    result_heading: "تم — ملفك جاهز",
    open: "فتح",
    show_in_folder: "إظهار في المجلد",
    save_as: "حفظ باسم…",
    continue_with: "تابع مع:",
};

const DE: Strings = Strings {
    search_hint: "Werkzeuge suchen… (Strg+K)",
    settings: "Einstellungen",
    drop_heading: "PDF-Dateien hier ablegen",
    drop_sub: "oder suchen Sie danach — Bilder und Office-Dokumente funktionieren auch.",
    browse_files: "Dateien durchsuchen…",
    chips: [
        ("PDF-Dateien zu einer Datei zusammenführen", "T-ORG-01"),
        ("PDF-Datei verkleinern", "T-CMP-01"),
        ("PDF-Datei in ein Word-Dokument umwandeln", "T-CFP-07"),
        ("Word-Dokument in eine PDF-Datei umwandeln", "T-C2P-01"),
        ("PDF-Dokument unterschreiben", "T-EDT-07"),
        ("PDF-Datei in einzelne Seiten aufteilen", "T-ORG-02"),
    ],
    popular_heading: "Am beliebtesten",
    popular: [
        ("PDF-Dateien zusammenführen", "Mehrere PDF-Dokumente in der von Ihnen gewählten Reihenfolge zu einem einzigen Dokument zusammenführen."),
        ("PDF-Datei komprimieren", "Verkleinern Sie eine PDF-Datei, damit sie sich leichter versenden oder speichern lässt."),
        ("PDF-Datei aufteilen", "Teilen Sie eine PDF-Datei in einzelne Seiten oder Seitenbereiche auf."),
        ("PDF in Word umwandeln", "Wandeln Sie eine PDF-Datei in ein bearbeitbares Word-Dokument um."),
        ("JPG in PDF umwandeln", "Wandeln Sie JPG-Bilder in ein PDF-Dokument um."),
        ("PDF-Datei bearbeiten", "Öffnen Sie eine PDF-Datei, um sie zu lesen und mit Anmerkungen zu versehen."),
    ],
    browse_heading: "Nach Kategorie durchsuchen",
    categories: [
        "Seiten organisieren",
        "In PDF umwandeln",
        "Aus PDF umwandeln",
        "Bearbeiten und kommentieren",
        "Optimieren und reparieren",
        "Schützen und teilen",
    ],
    back_home: "< Zurück zur Startseite",
    favourite: "Favorit",
    favourite_starred: "* Favorit",
    search_hint_short: "Strg+K für die Suche",
    step1_heading: "Schritt 1 — Dateien hinzufügen",
    tool_drop_label: "Legen Sie Dateien hier ab oder wählen Sie sie von Ihrem Computer aus.",
    add_more_files: "Weitere Dateien hinzufügen",
    options_heading: "Optionen",
    merge_blank: "Leere Seite zwischen den Dokumenten einfügen",
    merge_blank_expl: "Hält jedes Originaldokument im zusammengeführten Dokument optisch getrennt.",
    compress_smaller: "Kleinere Datei statt Qualität bevorzugen",
    compress_smaller_expl: "Stärkere Komprimierung: kleinere Ausgabedatei bei sichtbar geringerer Qualität.",
    no_options: "Dieses Werkzeug hat in diesem Prototyp keine weiteren Optionen — die Standardeinstellungen liefern bereits ein gutes Ergebnis.",
    output_name_label: "Name der Ausgabedatei",
    output_folder_label: "Ausgabeordner: derselbe Ordner wie die Eingabedatei.",
    run_merge: "PDF-Dateien zusammenführen",
    cancel: "Abbrechen",
    result_heading: "Fertig — Ihre Datei ist bereit",
    open: "Öffnen",
    show_in_folder: "Im Ordner anzeigen",
    save_as: "Speichern unter…",
    continue_with: "Weiter mit:",
};

/// The string table for a language.
pub fn strings(lang: Language) -> &'static Strings {
    match lang {
        Language::English => &EN,
        Language::Arabic => &AR,
        Language::German => &DE,
    }
}

/// Localised display name + one-line for a tool.
///
/// M11f: every registry tool is localised (all 22), not just the six
/// Most Popular ones of the spike. Returns `None` for an unknown id;
/// callers fall back to the registry's English name/one-line.
pub fn tool_display(lang: Language, tool_id: &str) -> Option<(&'static str, &'static str)> {
    tool_text(lang, tool_id).map(|t| (t.name, t.one_line))
}

/// Localised Run-button label for a tool page.
///
/// M11f: every registry tool is localised (all 22). Returns `None`
/// for an unknown id; callers fall back to the registry's English
/// `run_label`.
pub fn run_label(lang: Language, tool_id: &str) -> Option<&'static str> {
    tool_text(lang, tool_id).map(|t| t.run_label)
}

/// "N files added — K more needed before you can run" as ONE sentence
/// per language (arch §6.3: never join translated fragments in code
/// order). When `n >= min` the second clause is omitted.
pub fn files_status(lang: Language, n: usize, min: usize) -> String {
    match lang {
        Language::English => {
            if n < min {
                format!(
                    "{} file{} added — {} more needed before you can run",
                    n,
                    if n == 1 { "" } else { "s" },
                    min - n
                )
            } else {
                format!("{} file{} added", n, if n == 1 { "" } else { "s" })
            }
        }
        Language::Arabic => {
            if n < min {
                format!("الملفات المضافة: {} — يلزم {} إضافية قبل التشغيل", n, min - n)
            } else {
                format!("الملفات المضافة: {}", n)
            }
        }
        Language::German => {
            if n < min {
                format!(
                    "{} Datei{} hinzugefügt — noch {} nötig, bevor Sie starten können",
                    n,
                    if n == 1 { "" } else { "en" },
                    min - n
                )
            } else {
                format!(
                    "{} Datei{} hinzugefügt",
                    n,
                    if n == 1 { "" } else { "en" }
                )
            }
        }
    }
}

/// One file-list row: index, Latin file name, size, page count.
///
/// The file name, the size ("2.5 MB") and the digits stay left-to-right
/// inside the RTL text (arch §6.4); only the surrounding words are
/// translated. `pages` is `None` while the count is still unknown.
pub fn file_row(lang: Language, index: usize, name: &str, size: &str, pages: Option<u32>) -> String {
    match lang {
        Language::English => format!(
            "{}. {}  —  {}  —  {}",
            index,
            name,
            size,
            match pages {
                Some(p) => format!("{} pages", p),
                None => "pages…".to_string(),
            }
        ),
        Language::Arabic => format!(
            "{}. {}  —  {}  —  {}",
            index,
            name,
            size,
            match pages {
                Some(p) => format!("{} صفحة", p),
                None => "الصفحات…".to_string(),
            }
        ),
        Language::German => format!(
            "{}. {}  —  {}  —  {}",
            index,
            name,
            size,
            match pages {
                Some(p) => format!("{} Seiten", p),
                None => "Seiten…".to_string(),
            }
        ),
    }
}

/// Disabled-Run reason beside the primary button (ui-spec §5.4), as one
/// sentence. `tool_name` is the tool's display name in this language.
pub fn run_disabled_reason(lang: Language, missing: usize, tool_name: &str, min: usize) -> String {
    match lang {
        Language::English => format!(
            "Add {} more file{} — {} needs at least {}.",
            missing,
            if missing == 1 { "" } else { "s" },
            tool_name,
            min
        ),
        Language::Arabic => format!(
            "أضف {} ملفات أخرى — {} يحتاج إلى {} على الأقل.",
            missing, tool_name, min
        ),
        Language::German => format!(
            "Fügen Sie noch {} Datei{} hinzu — {} benötigt mindestens {}.",
            missing,
            if missing == 1 { "" } else { "en" },
            tool_name,
            min
        ),
    }
}

/// "Working… N%" progress text beside the primary button.
pub fn working_text(lang: Language, percent: u32) -> String {
    match lang {
        Language::English => format!("Working… {}%", percent),
        Language::Arabic => format!("جارٍ العمل… {}%", percent),
        Language::German => format!("Wird ausgeführt… {}%", percent),
    }
}

// ---------------------------------------------------------------------------
// M11f — full-registry, job and dialog strings
// ---------------------------------------------------------------------------
//
// Boss decision (M11f): translate EVERYTHING — all 182 counted
// positions, including tool and category names, not just the 14 new
// strings of M11. The Arabic and German rows below were composed
// fresh for this application (clean-room: nothing copied from any
// existing application's locale files). The English rows repeat this
// repo's own wording verbatim.
//
// Where an English string already had a spike translation
// (`Strings.popular`, `Strings.chips`, `Strings.run_merge`), the
// M11f row reuses that translation verbatim, so one English string
// never renders two different ways.
//
// What is NOT translated here, deliberately:
// * registry search keys (`keywords`, `synonyms`, file-type lists):
//   they are matching data, not display strings — they already
//   include Vietnamese search words and work in every UI language.
// * engine notes that ride inside a job note (`pdf-core` outcome
//   notes such as "no reduction was possible", per-file image
//   failure reasons, the OCR strength name): those strings live in
//   `pdf-core`, outside this milestone's app-crate scope, and are
//   appended verbatim after the translated sentence.

/// Localised display strings for one registry tool: name, one-line,
/// task sentence and Run-button label, in one language.
#[derive(Debug, Clone, Copy)]
pub struct ToolText {
    pub name: &'static str,
    pub one_line: &'static str,
    pub task_sentence: &'static str,
    pub run_label: &'static str,
}

/// Localised registry strings: all 22 tools plus the palette
/// headings that are not already in [`Strings`]. Category names
/// reuse `Strings.categories` (same order as
/// `registry::CATEGORIES`) and the "Most Popular" heading reuses
/// `Strings.popular_heading`, so they are not duplicated here.
pub struct RegistryStrings {
    /// (tool id, localised text) for all 22 registry tools, in
    /// registry order.
    pub tools: [(&'static str, ToolText); 22],
    /// "to PDF" direction heading (ui-spec §3.2).
    pub heading_to_pdf: &'static str,
    /// "from PDF" direction heading (ui-spec §3.2).
    pub heading_from_pdf: &'static str,
    /// Empty-query palette heading: Favourites (ui-spec §3.6).
    pub heading_favourites: &'static str,
    /// Empty-query palette heading: Recently used (ui-spec §3.6).
    pub heading_recently_used: &'static str,
}

const REGISTRY_EN: RegistryStrings = RegistryStrings {
    tools: [
        (
            "T-ORG-01",
            ToolText {
                name: "Merge PDF",
                one_line: "Combine several PDFs into one document, in the order you choose.",
                task_sentence: "Combine PDFs into one",
                run_label: "Merge PDFs",
            },
        ),
        (
            "T-CMP-01",
            ToolText {
                name: "Compress PDF",
                one_line: "Make a PDF smaller so it is easier to send or store.",
                task_sentence: "Make a PDF smaller",
                run_label: "Compress PDF",
            },
        ),
        (
            "T-ORG-02",
            ToolText {
                name: "Split PDF",
                one_line: "Split one PDF into separate pages or page ranges.",
                task_sentence: "Split a PDF into pages",
                run_label: "Split PDF",
            },
        ),
        (
            "T-CFP-07",
            ToolText {
                name: "PDF to Word",
                one_line: "Turn a PDF into an editable Word document.",
                task_sentence: "Turn a PDF into Word",
                run_label: "Convert to Word",
            },
        ),
        (
            "T-C2P-04",
            ToolText {
                name: "JPG to PDF",
                one_line: "Turn JPG images into a PDF document.",
                task_sentence: "Turn JPG images into a PDF",
                run_label: "Convert to PDF",
            },
        ),
        (
            "T-EDT-01",
            ToolText {
                name: "Edit PDF",
                one_line: "Open a PDF to read it and mark it up.",
                task_sentence: "Edit a PDF",
                run_label: "Open Editor",
            },
        ),
        (
            "T-C2P-01",
            ToolText {
                name: "Word to PDF",
                one_line: "Turn a Word document into a PDF.",
                task_sentence: "Turn Word into a PDF",
                run_label: "Convert to PDF",
            },
        ),
        (
            "T-EDT-07",
            ToolText {
                name: "Sign PDF",
                one_line: "Add a visible signature to a PDF.",
                task_sentence: "Sign a PDF",
                run_label: "Sign PDF",
            },
        ),
        (
            "T-ORG-09",
            ToolText {
                name: "Rotate PDF",
                one_line: "Turn the pages of a PDF to the right way up.",
                task_sentence: "Rotate a PDF",
                run_label: "Rotate PDF",
            },
        ),
        (
            "T-CFP-01",
            ToolText {
                name: "PDF to JPG",
                one_line: "Turn PDF pages into JPG images.",
                task_sentence: "Turn a PDF into JPG images",
                run_label: "Convert to JPG",
            },
        ),
        (
            "T-CFP-12",
            ToolText {
                name: "PDF to Text",
                one_line: "Pull the plain text out of a PDF.",
                task_sentence: "Get the text out of a PDF",
                run_label: "Extract Text",
            },
        ),
        (
            "T-OCR-01",
            ToolText {
                name: "OCR PDF",
                one_line: "Make scanned pages searchable by recognising their text.",
                task_sentence: "Make a scanned PDF searchable",
                run_label: "Run OCR",
            },
        ),
        (
            "T-ORG-03",
            ToolText {
                name: "PDF Multi Tool",
                one_line: "Merge, split, reorder, rotate, delete, duplicate and extract pages in one place.",
                task_sentence: "Fix up pages in one place",
                run_label: "Organize Pages",
            },
        ),
        (
            "T-ORG-04",
            ToolText {
                name: "Duplicate & Organize",
                one_line: "Copy pages, put them in the order you want, and remove the ones you do not need.",
                task_sentence: "Copy and reorder pages",
                run_label: "Organize Pages",
            },
        ),
        (
            "T-SEC-01",
            ToolText {
                name: "Protect PDF",
                one_line: "Lock a PDF with a password so only people who know it can open it.",
                task_sentence: "Lock a PDF with a password",
                run_label: "Protect PDF",
            },
        ),
        (
            "T-SEC-02",
            ToolText {
                name: "Unlock PDF",
                one_line: "Remove the open password from a PDF you already know the password for.",
                task_sentence: "Remove a PDF password",
                run_label: "Unlock PDF",
            },
        ),
        (
            "T-C2P-11",
            ToolText {
                name: "Images to PDF",
                one_line: "Build one PDF from a set of images, even in mixed formats.",
                task_sentence: "Turn a set of images into one PDF",
                run_label: "Convert to PDF",
            },
        ),
        (
            "T-CFP-02",
            ToolText {
                name: "PDF to PNG",
                one_line: "Save each page of a PDF as a PNG image.",
                task_sentence: "Save PDF pages as PNG images",
                run_label: "Convert to PNG",
            },
        ),
        (
            "T-CFP-03",
            ToolText {
                name: "PDF to WebP",
                one_line: "Save each page of a PDF as a WebP image.",
                task_sentence: "Save PDF pages as WebP images",
                run_label: "Convert to WebP",
            },
        ),
        (
            "T-CFP-04",
            ToolText {
                name: "PDF to BMP",
                one_line: "Save each page of a PDF as a BMP image.",
                task_sentence: "Save PDF pages as BMP images",
                run_label: "Convert to BMP",
            },
        ),
        (
            "T-CFP-05",
            ToolText {
                name: "PDF to TIFF",
                one_line: "Save each page of a PDF as a TIFF image.",
                task_sentence: "Save PDF pages as TIFF images",
                run_label: "Convert to TIFF",
            },
        ),
        (
            "T-CFP-06",
            ToolText {
                name: "PDF to SVG",
                one_line: "Save each page of a PDF as a scalable vector graphic.",
                task_sentence: "Save PDF pages as SVG graphics",
                run_label: "Convert to SVG",
            },
        ),
    ],
    heading_to_pdf: "to PDF",
    heading_from_pdf: "from PDF",
    heading_favourites: "Favourites",
    heading_recently_used: "Recently used",
};

const REGISTRY_AR: RegistryStrings = RegistryStrings {
    tools: [
        (
            "T-ORG-01",
            ToolText {
                name: "دمج PDF",
                one_line: "اجمع عدة ملفات PDF في مستند واحد بالترتيب الذي تختاره.",
                task_sentence: "ادمج ملفات PDF في ملف واحد",
                run_label: "دمج ملفات PDF",
            },
        ),
        (
            "T-CMP-01",
            ToolText {
                name: "ضغط PDF",
                one_line: "اجعل ملف PDF أصغر ليسهل إرساله أو تخزينه.",
                task_sentence: "اجعل ملف PDF أصغر",
                run_label: "ضغط PDF",
            },
        ),
        (
            "T-ORG-02",
            ToolText {
                name: "تقسيم PDF",
                one_line: "قسّم ملف PDF واحداً إلى صفحات أو نطاقات منفصلة.",
                task_sentence: "قسّم ملف PDF إلى صفحات",
                run_label: "تقسيم PDF",
            },
        ),
        (
            "T-CFP-07",
            ToolText {
                name: "PDF إلى Word",
                one_line: "حوّل ملف PDF إلى مستند Word قابل للتحرير.",
                task_sentence: "حوّل PDF إلى Word",
                run_label: "التحويل إلى Word",
            },
        ),
        (
            "T-C2P-04",
            ToolText {
                name: "JPG إلى PDF",
                one_line: "حوّل صور JPG إلى مستند PDF.",
                task_sentence: "حوّل صور JPG إلى PDF",
                run_label: "التحويل إلى PDF",
            },
        ),
        (
            "T-EDT-01",
            ToolText {
                name: "تحرير PDF",
                one_line: "افتح ملف PDF لقراءته وإضافة ملاحظات إليه.",
                task_sentence: "حرّر ملف PDF",
                run_label: "فتح المحرر",
            },
        ),
        (
            "T-C2P-01",
            ToolText {
                name: "Word إلى PDF",
                one_line: "حوّل مستند Word إلى PDF.",
                task_sentence: "حوّل Word إلى PDF",
                run_label: "التحويل إلى PDF",
            },
        ),
        (
            "T-EDT-07",
            ToolText {
                name: "توقيع PDF",
                one_line: "أضف توقيعاً مرئياً إلى ملف PDF.",
                task_sentence: "وقّع ملف PDF",
                run_label: "توقيع PDF",
            },
        ),
        (
            "T-ORG-09",
            ToolText {
                name: "تدوير PDF",
                one_line: "أدر صفحات ملف PDF إلى الاتجاه الصحيح.",
                task_sentence: "دوّر ملف PDF",
                run_label: "تدوير PDF",
            },
        ),
        (
            "T-CFP-01",
            ToolText {
                name: "PDF إلى JPG",
                one_line: "حوّل صفحات PDF إلى صور JPG.",
                task_sentence: "حوّل PDF إلى صور JPG",
                run_label: "التحويل إلى JPG",
            },
        ),
        (
            "T-CFP-12",
            ToolText {
                name: "PDF إلى نص",
                one_line: "استخرج النص العادي من ملف PDF.",
                task_sentence: "استخرج النص من ملف PDF",
                run_label: "استخراج النص",
            },
        ),
        (
            "T-OCR-01",
            ToolText {
                name: "التعرف الضوئي على PDF",
                one_line: "اجعل الصفحات الممسوحة قابلة للبحث بالتعرف على نصها.",
                task_sentence: "اجعل ملف PDF الممسوح قابلاً للبحث",
                run_label: "تشغيل التعرف الضوئي",
            },
        ),
        (
            "T-ORG-03",
            ToolText {
                name: "أداة PDF المتعددة",
                one_line: "ادمج الصفحات وقسّمها وأعد ترتيبها ودوّرها واحذفها وكرّرها واستخرجها في مكان واحد.",
                task_sentence: "رتّب الصفحات في مكان واحد",
                run_label: "تنظيم الصفحات",
            },
        ),
        (
            "T-ORG-04",
            ToolText {
                name: "التكرار والتنظيم",
                one_line: "انسخ الصفحات ورتّبها بالترتيب الذي تريده وأزل الصفحات التي لا تحتاج إليها.",
                task_sentence: "انسخ الصفحات وأعد ترتيبها",
                run_label: "تنظيم الصفحات",
            },
        ),
        (
            "T-SEC-01",
            ToolText {
                name: "حماية PDF",
                one_line: "اقفل ملف PDF بكلمة مرور بحيث لا يفتحه إلا من يعرفها.",
                task_sentence: "اقفل ملف PDF بكلمة مرور",
                run_label: "حماية PDF",
            },
        ),
        (
            "T-SEC-02",
            ToolText {
                name: "إلغاء قفل PDF",
                one_line: "أزل كلمة مرور الفتح من ملف PDF تعرف كلمة مروره.",
                task_sentence: "أزل كلمة مرور PDF",
                run_label: "إلغاء قفل PDF",
            },
        ),
        (
            "T-C2P-11",
            ToolText {
                name: "الصور إلى PDF",
                one_line: "أنشئ ملف PDF واحداً من مجموعة صور، حتى بتنسيقات مختلطة.",
                task_sentence: "حوّل مجموعة صور إلى ملف PDF واحد",
                run_label: "التحويل إلى PDF",
            },
        ),
        (
            "T-CFP-02",
            ToolText {
                name: "PDF إلى PNG",
                one_line: "احفظ كل صفحة من ملف PDF كصورة PNG.",
                task_sentence: "احفظ صفحات PDF كصور PNG",
                run_label: "التحويل إلى PNG",
            },
        ),
        (
            "T-CFP-03",
            ToolText {
                name: "PDF إلى WebP",
                one_line: "احفظ كل صفحة من ملف PDF كصورة WebP.",
                task_sentence: "احفظ صفحات PDF كصور WebP",
                run_label: "التحويل إلى WebP",
            },
        ),
        (
            "T-CFP-04",
            ToolText {
                name: "PDF إلى BMP",
                one_line: "احفظ كل صفحة من ملف PDF كصورة BMP.",
                task_sentence: "احفظ صفحات PDF كصور BMP",
                run_label: "التحويل إلى BMP",
            },
        ),
        (
            "T-CFP-05",
            ToolText {
                name: "PDF إلى TIFF",
                one_line: "احفظ كل صفحة من ملف PDF كصورة TIFF.",
                task_sentence: "احفظ صفحات PDF كصور TIFF",
                run_label: "التحويل إلى TIFF",
            },
        ),
        (
            "T-CFP-06",
            ToolText {
                name: "PDF إلى SVG",
                one_line: "احفظ كل صفحة من ملف PDF كرسم متجهي قابل للتوسيع.",
                task_sentence: "احفظ صفحات PDF كرسوم SVG",
                run_label: "التحويل إلى SVG",
            },
        ),
    ],
    heading_to_pdf: "إلى PDF",
    heading_from_pdf: "من PDF",
    heading_favourites: "المفضلة",
    heading_recently_used: "المستخدمة مؤخراً",
};

const REGISTRY_DE: RegistryStrings = RegistryStrings {
    tools: [
        (
            "T-ORG-01",
            ToolText {
                name: "PDF-Dateien zusammenführen",
                one_line: "Mehrere PDF-Dokumente in der von Ihnen gewählten Reihenfolge zu einem einzigen Dokument zusammenführen.",
                task_sentence: "PDF-Dateien zu einer Datei zusammenführen",
                run_label: "PDF-Dateien zusammenführen",
            },
        ),
        (
            "T-CMP-01",
            ToolText {
                name: "PDF-Datei komprimieren",
                one_line: "Verkleinern Sie eine PDF-Datei, damit sie sich leichter versenden oder speichern lässt.",
                task_sentence: "PDF-Datei verkleinern",
                run_label: "PDF-Datei komprimieren",
            },
        ),
        (
            "T-ORG-02",
            ToolText {
                name: "PDF-Datei aufteilen",
                one_line: "Teilen Sie eine PDF-Datei in einzelne Seiten oder Seitenbereiche auf.",
                task_sentence: "PDF-Datei in Seiten aufteilen",
                run_label: "PDF-Datei aufteilen",
            },
        ),
        (
            "T-CFP-07",
            ToolText {
                name: "PDF in Word umwandeln",
                one_line: "Wandeln Sie eine PDF-Datei in ein bearbeitbares Word-Dokument um.",
                task_sentence: "PDF-Datei in Word umwandeln",
                run_label: "In Word umwandeln",
            },
        ),
        (
            "T-C2P-04",
            ToolText {
                name: "JPG in PDF umwandeln",
                one_line: "Wandeln Sie JPG-Bilder in ein PDF-Dokument um.",
                task_sentence: "JPG-Bilder in PDF umwandeln",
                run_label: "In PDF umwandeln",
            },
        ),
        (
            "T-EDT-01",
            ToolText {
                name: "PDF-Datei bearbeiten",
                one_line: "Öffnen Sie eine PDF-Datei, um sie zu lesen und mit Anmerkungen zu versehen.",
                task_sentence: "PDF-Datei bearbeiten",
                run_label: "Editor öffnen",
            },
        ),
        (
            "T-C2P-01",
            ToolText {
                name: "Word in PDF umwandeln",
                one_line: "Wandeln Sie ein Word-Dokument in eine PDF-Datei um.",
                task_sentence: "Word in PDF umwandeln",
                run_label: "In PDF umwandeln",
            },
        ),
        (
            "T-EDT-07",
            ToolText {
                name: "PDF-Dokument unterschreiben",
                one_line: "Fügen Sie einer PDF-Datei eine sichtbare Unterschrift hinzu.",
                task_sentence: "PDF-Dokument unterschreiben",
                run_label: "PDF unterschreiben",
            },
        ),
        (
            "T-ORG-09",
            ToolText {
                name: "PDF-Datei drehen",
                one_line: "Drehen Sie die Seiten einer PDF-Datei in die richtige Ausrichtung.",
                task_sentence: "PDF-Datei drehen",
                run_label: "PDF drehen",
            },
        ),
        (
            "T-CFP-01",
            ToolText {
                name: "PDF in JPG umwandeln",
                one_line: "Wandeln Sie PDF-Seiten in JPG-Bilder um.",
                task_sentence: "PDF-Datei in JPG-Bilder umwandeln",
                run_label: "In JPG umwandeln",
            },
        ),
        (
            "T-CFP-12",
            ToolText {
                name: "PDF in Text umwandeln",
                one_line: "Entnehmen Sie einer PDF-Datei den reinen Text.",
                task_sentence: "Text aus einer PDF-Datei entnehmen",
                run_label: "Text extrahieren",
            },
        ),
        (
            "T-OCR-01",
            ToolText {
                name: "OCR für PDF",
                one_line: "Machen Sie gescannte Seiten durch Texterkennung durchsuchbar.",
                task_sentence: "Gescannte PDF-Datei durchsuchbar machen",
                run_label: "OCR ausführen",
            },
        ),
        (
            "T-ORG-03",
            ToolText {
                name: "PDF-Multiwerkzeug",
                one_line: "Führen Sie Seiten an einem Ort zusammen, teilen Sie sie auf, ordnen Sie sie neu, drehen Sie sie, löschen Sie sie, duplizieren Sie sie und entnehmen Sie sie.",
                task_sentence: "Seiten an einem Ort ordnen",
                run_label: "Seiten organisieren",
            },
        ),
        (
            "T-ORG-04",
            ToolText {
                name: "Duplizieren und organisieren",
                one_line: "Kopieren Sie Seiten, bringen Sie sie in die gewünschte Reihenfolge und entfernen Sie die Seiten, die Sie nicht benötigen.",
                task_sentence: "Seiten kopieren und neu ordnen",
                run_label: "Seiten organisieren",
            },
        ),
        (
            "T-SEC-01",
            ToolText {
                name: "PDF-Datei schützen",
                one_line: "Sperren Sie eine PDF-Datei mit einem Passwort, sodass nur Personen sie öffnen können, die es kennen.",
                task_sentence: "PDF-Datei mit einem Passwort sperren",
                run_label: "PDF schützen",
            },
        ),
        (
            "T-SEC-02",
            ToolText {
                name: "PDF-Datei entsperren",
                one_line: "Entfernen Sie das Öffnungspasswort aus einer PDF-Datei, deren Passwort Sie bereits kennen.",
                task_sentence: "PDF-Passwort entfernen",
                run_label: "PDF entsperren",
            },
        ),
        (
            "T-C2P-11",
            ToolText {
                name: "Bilder in PDF umwandeln",
                one_line: "Erstellen Sie aus mehreren Bildern – auch in gemischten Formaten – eine einzige PDF-Datei.",
                task_sentence: "Mehrere Bilder in eine PDF-Datei umwandeln",
                run_label: "In PDF umwandeln",
            },
        ),
        (
            "T-CFP-02",
            ToolText {
                name: "PDF in PNG umwandeln",
                one_line: "Speichern Sie jede Seite einer PDF-Datei als PNG-Bild.",
                task_sentence: "PDF-Seiten als PNG-Bilder speichern",
                run_label: "In PNG umwandeln",
            },
        ),
        (
            "T-CFP-03",
            ToolText {
                name: "PDF in WebP umwandeln",
                one_line: "Speichern Sie jede Seite einer PDF-Datei als WebP-Bild.",
                task_sentence: "PDF-Seiten als WebP-Bilder speichern",
                run_label: "In WebP umwandeln",
            },
        ),
        (
            "T-CFP-04",
            ToolText {
                name: "PDF in BMP umwandeln",
                one_line: "Speichern Sie jede Seite einer PDF-Datei als BMP-Bild.",
                task_sentence: "PDF-Seiten als BMP-Bilder speichern",
                run_label: "In BMP umwandeln",
            },
        ),
        (
            "T-CFP-05",
            ToolText {
                name: "PDF in TIFF umwandeln",
                one_line: "Speichern Sie jede Seite einer PDF-Datei als TIFF-Bild.",
                task_sentence: "PDF-Seiten als TIFF-Bilder speichern",
                run_label: "In TIFF umwandeln",
            },
        ),
        (
            "T-CFP-06",
            ToolText {
                name: "PDF in SVG umwandeln",
                one_line: "Speichern Sie jede Seite einer PDF-Datei als skalierbare Vektorgrafik.",
                task_sentence: "PDF-Seiten als SVG-Grafiken speichern",
                run_label: "In SVG umwandeln",
            },
        ),
    ],
    heading_to_pdf: "in PDF",
    heading_from_pdf: "aus PDF",
    heading_favourites: "Favoriten",
    heading_recently_used: "Zuletzt verwendet",
};

/// The registry string table for a language.
pub fn registry_strings(lang: Language) -> &'static RegistryStrings {
    match lang {
        Language::English => &REGISTRY_EN,
        Language::Arabic => &REGISTRY_AR,
        Language::German => &REGISTRY_DE,
    }
}

/// Localised display strings for one registry tool, or `None` for an
/// unknown id.
pub fn tool_text(lang: Language, tool_id: &str) -> Option<&'static ToolText> {
    registry_strings(lang)
        .tools
        .iter()
        .find(|(id, _)| *id == tool_id)
        .map(|(_, text)| text)
}

/// Localised name of one of the six browse categories (ui-spec §2.2).
/// `category_en` is the English name as stored in the registry.
/// Returns `None` for an unknown category.
pub fn category_name(lang: Language, category_en: &str) -> Option<&'static str> {
    strings(Language::English)
        .categories
        .iter()
        .position(|c| *c == category_en)
        .map(|i| strings(lang).categories[i])
}

/// Localised palette heading. `heading_en` is the English heading
/// produced by the registry (`"to PDF"`, `"from PDF"`,
/// `"Favourites"`, `"Recently used"`, `"Most Popular"`).
/// Returns `None` for an unknown heading.
pub fn palette_heading(lang: Language, heading_en: &str) -> Option<&'static str> {
    let table = registry_strings(lang);
    match heading_en {
        "to PDF" => Some(table.heading_to_pdf),
        "from PDF" => Some(table.heading_from_pdf),
        "Favourites" => Some(table.heading_favourites),
        "Recently used" => Some(table.heading_recently_used),
        "Most Popular" => Some(strings(lang).popular_heading),
        _ => None,
    }
}

/// Filter labels for the native file picker
/// (`dialogs::pick_pdf_files_async`): (PDF files, All files).
pub fn dialog_filter_labels(lang: Language) -> (&'static str, &'static str) {
    match lang {
        Language::English => ("PDF files", "All files"),
        Language::Arabic => ("ملفات PDF", "كل الملفات"),
        Language::German => ("PDF-Dateien", "Alle Dateien"),
    }
}

// ---------------------------------------------------------------------------
// Job strings (M11f)
// ---------------------------------------------------------------------------

/// Every user-facing message template the job runner (`job.rs`) can
/// produce, in one language. `{}` placeholders are filled by the
/// runner: a file name, an OS reason, a byte count, a percentage, or
/// the OCR strength name — values that stay untranslated by nature
/// (file names, numbers, engine detail).
///
/// Notes (`JobOutput.note`) are translated here too, even though the
/// result panel does not render `note` yet — the gap is recorded in
/// the M11f coverage report and the final worker's handoff, and the
/// translations are in place for when rendering lands.
pub struct JobStrings {
    /// `"{}" is not a PDF file.` (`{}` = file name)
    pub not_pdf: &'static str,
    /// `"{}" could not be read as a PDF (the file may be damaged).`
    pub unparseable: &'static str,
    /// `"{}" is password-protected. Add the password to continue.`
    pub encrypted_no_password: &'static str,
    /// `"{}" has no password to remove.`
    pub not_protected: &'static str,
    /// `OCR is unavailable: {}` (`{}` = engine detail)
    pub engine_unavailable: &'static str,
    /// `The password for "{}" is wrong.`
    pub wrong_password: &'static str,
    /// `"{}" has no pages.`
    pub empty_document: &'static str,
    /// `Could not read or write the file ({}).` (`{}` = OS reason)
    pub io_error: &'static str,
    /// `Could not process the file (damaged or unsupported PDF).`
    pub process_failed: &'static str,
    /// `The job was cancelled.`
    pub job_cancelled: &'static str,
    /// `Could not process "{}" (damaged or unsupported PDF).`
    pub process_file_failed: &'static str,
    /// `Could not read "{}".`
    pub could_not_read_file: &'static str,
    /// `Could not write "{}": {}.` (`{}` = name, `{}` = OS reason)
    pub could_not_write_file: &'static str,
    /// `No input files were provided.`
    pub no_inputs: &'static str,
    /// `This tool is not built yet.`
    pub tool_not_built: &'static str,
    /// `PDF to Images needs one input file.`
    pub images_needs_one: &'static str,
    /// `PDF to Images needs exactly one input file.`
    pub images_needs_exactly_one: &'static str,
    /// `PDF to SVG is not built yet — it needs a vector export path.`
    pub svg_not_built: &'static str,
    /// `PDF to Text needs one input file.`
    pub pdf_to_text_needs_one: &'static str,
    /// `PDF to Text needs exactly one input file.`
    pub pdf_to_text_needs_exactly_one: &'static str,
    /// `Compress needs one input file.`
    pub compress_needs_one: &'static str,
    /// `Compress needs exactly one input file.`
    pub compress_needs_exactly_one: &'static str,
    /// `OCR needs one input file.`
    pub ocr_needs_one: &'static str,
    /// `OCR needs exactly one input file.`
    pub ocr_needs_exactly_one: &'static str,
    /// `Protect needs one input file.`
    pub protect_needs_one: &'static str,
    /// `Protect needs exactly one input file.`
    pub protect_needs_exactly_one: &'static str,
    /// `Enter a password to protect this file.`
    pub enter_protect_password: &'static str,
    /// `This file is already protected. Enter its current password first.`
    pub already_protected: &'static str,
    /// `Unlock needs one input file.`
    pub unlock_needs_one: &'static str,
    /// `Unlock needs exactly one input file.`
    pub unlock_needs_exactly_one: &'static str,
    /// `Enter the current password to unlock this file.`
    pub enter_unlock_password: &'static str,
    /// `Split needs one input file.`
    pub split_needs_one: &'static str,
    /// `Split needs exactly one input file.`
    pub split_needs_exactly_one: &'static str,
    /// Note: `{} could not be converted ({}).`
    /// (`{}` = file name, `{}` = engine reason, untranslated)
    pub image_convert_failed: &'static str,
    /// Note: `Compressed from {} bytes to {} bytes ({}% smaller).`
    pub compress_note: &'static str,
    /// Note: `No page needed recognition — every page already has text.`
    pub ocr_none_needed: &'static str,
    /// Note: `The output is password-protected ({}).`
    /// (`{}` = strength name, e.g. `AES-256`)
    pub protect_note: &'static str,
    /// Note: `The output is no longer password-protected.`
    pub unlock_note: &'static str,
}

const JOB_EN: JobStrings = JobStrings {
    not_pdf: "\"{}\" is not a PDF file.",
    unparseable: "\"{}\" could not be read as a PDF (the file may be damaged).",
    encrypted_no_password: "\"{}\" is password-protected. Add the password to continue.",
    not_protected: "\"{}\" has no password to remove.",
    engine_unavailable: "OCR is unavailable: {}",
    wrong_password: "The password for \"{}\" is wrong.",
    empty_document: "\"{}\" has no pages.",
    io_error: "Could not read or write the file ({}).",
    process_failed: "Could not process the file (damaged or unsupported PDF).",
    job_cancelled: "The job was cancelled.",
    process_file_failed: "Could not process \"{}\" (damaged or unsupported PDF).",
    could_not_read_file: "Could not read \"{}\".",
    could_not_write_file: "Could not write \"{}\": {}.",
    no_inputs: "No input files were provided.",
    tool_not_built: "This tool is not built yet.",
    images_needs_one: "PDF to Images needs one input file.",
    images_needs_exactly_one: "PDF to Images needs exactly one input file.",
    svg_not_built: "PDF to SVG is not built yet — it needs a vector export path.",
    pdf_to_text_needs_one: "PDF to Text needs one input file.",
    pdf_to_text_needs_exactly_one: "PDF to Text needs exactly one input file.",
    compress_needs_one: "Compress needs one input file.",
    compress_needs_exactly_one: "Compress needs exactly one input file.",
    ocr_needs_one: "OCR needs one input file.",
    ocr_needs_exactly_one: "OCR needs exactly one input file.",
    protect_needs_one: "Protect needs one input file.",
    protect_needs_exactly_one: "Protect needs exactly one input file.",
    enter_protect_password: "Enter a password to protect this file.",
    already_protected: "This file is already protected. Enter its current password first.",
    unlock_needs_one: "Unlock needs one input file.",
    unlock_needs_exactly_one: "Unlock needs exactly one input file.",
    enter_unlock_password: "Enter the current password to unlock this file.",
    split_needs_one: "Split needs one input file.",
    split_needs_exactly_one: "Split needs exactly one input file.",
    image_convert_failed: "{} could not be converted ({}).",
    compress_note: "Compressed from {} bytes to {} bytes ({}% smaller).",
    ocr_none_needed: "No page needed recognition — every page already has text.",
    protect_note: "The output is password-protected ({}).",
    unlock_note: "The output is no longer password-protected.",
};

const JOB_AR: JobStrings = JobStrings {
    not_pdf: "\"{}\" ليس ملف PDF.",
    unparseable: "تعذّرت قراءة \"{}\" كملف PDF (قد يكون الملف تالفاً).",
    encrypted_no_password: "\"{}\" محمي بكلمة مرور. أضف كلمة المرور للمتابعة.",
    not_protected: "\"{}\" ليس له كلمة مرور لإزالتها.",
    engine_unavailable: "التعرف الضوئي غير متاح: {}",
    wrong_password: "كلمة المرور الخاصة بـ \"{}\" غير صحيحة.",
    empty_document: "\"{}\" لا يحتوي على صفحات.",
    io_error: "تعذّرت قراءة الملف أو كتابته ({}).",
    process_failed: "تعذّرت معالجة الملف (ملف PDF تالف أو غير مدعوم).",
    job_cancelled: "تم إلغاء المهمة.",
    process_file_failed: "تعذّرت معالجة \"{}\" (ملف PDF تالف أو غير مدعوم).",
    could_not_read_file: "تعذّرت قراءة \"{}\".",
    could_not_write_file: "تعذّرت كتابة \"{}\": {}.",
    no_inputs: "لم يتم تقديم أي ملفات إدخال.",
    tool_not_built: "هذه الأداة غير مبنية بعد.",
    images_needs_one: "تحويل PDF إلى صور يحتاج إلى ملف إدخال واحد.",
    images_needs_exactly_one: "تحويل PDF إلى صور يحتاج إلى ملف إدخال واحد بالضبط.",
    svg_not_built: "تحويل PDF إلى SVG غير مبني بعد — يحتاج إلى مسار تصدير متجهي.",
    pdf_to_text_needs_one: "تحويل PDF إلى نص يحتاج إلى ملف إدخال واحد.",
    pdf_to_text_needs_exactly_one: "تحويل PDF إلى نص يحتاج إلى ملف إدخال واحد بالضبط.",
    compress_needs_one: "الضغط يحتاج إلى ملف إدخال واحد.",
    compress_needs_exactly_one: "الضغط يحتاج إلى ملف إدخال واحد بالضبط.",
    ocr_needs_one: "التعرف الضوئي يحتاج إلى ملف إدخال واحد.",
    ocr_needs_exactly_one: "التعرف الضوئي يحتاج إلى ملف إدخال واحد بالضبط.",
    protect_needs_one: "الحماية تحتاج إلى ملف إدخال واحد.",
    protect_needs_exactly_one: "الحماية تحتاج إلى ملف إدخال واحد بالضبط.",
    enter_protect_password: "أدخل كلمة مرور لحماية هذا الملف.",
    already_protected: "هذا الملف محمي بالفعل. أدخل كلمة مروره الحالية أولاً.",
    unlock_needs_one: "إلغاء القفل يحتاج إلى ملف إدخال واحد.",
    unlock_needs_exactly_one: "إلغاء القفل يحتاج إلى ملف إدخال واحد بالضبط.",
    enter_unlock_password: "أدخل كلمة المرور الحالية لإلغاء قفل هذا الملف.",
    split_needs_one: "التقسيم يحتاج إلى ملف إدخال واحد.",
    split_needs_exactly_one: "التقسيم يحتاج إلى ملف إدخال واحد بالضبط.",
    image_convert_failed: "تعذّر تحويل \"{}\" ({}).",
    compress_note: "تم الضغط من {} بايت إلى {} بايت (أصغر بنسبة {}٪).",
    ocr_none_needed: "لا صفحة تحتاج إلى تعرف — كل صفحة تحتوي على نص بالفعل.",
    protect_note: "الإخراج محمي بكلمة مرور ({}).",
    unlock_note: "الإخراج لم يعد محمياً بكلمة مرور.",
};

const JOB_DE: JobStrings = JobStrings {
    not_pdf: "\"{}\" ist keine PDF-Datei.",
    unparseable: "\"{}\" konnte nicht als PDF gelesen werden (die Datei ist möglicherweise beschädigt).",
    encrypted_no_password: "\"{}\" ist passwortgeschützt. Geben Sie das Passwort ein, um fortzufahren.",
    not_protected: "\"{}\" hat kein Passwort, das entfernt werden könnte.",
    engine_unavailable: "OCR ist nicht verfügbar: {}",
    wrong_password: "Das Passwort für \"{}\" ist falsch.",
    empty_document: "\"{}\" hat keine Seiten.",
    io_error: "Die Datei konnte nicht gelesen oder geschrieben werden ({}).",
    process_failed: "Die Datei konnte nicht verarbeitet werden (beschädigte oder nicht unterstützte PDF-Datei).",
    job_cancelled: "Der Auftrag wurde abgebrochen.",
    process_file_failed: "\"{}\" konnte nicht verarbeitet werden (beschädigte oder nicht unterstützte PDF-Datei).",
    could_not_read_file: "\"{}\" konnte nicht gelesen werden.",
    could_not_write_file: "\"{}\" konnte nicht geschrieben werden: {}.",
    no_inputs: "Es wurden keine Eingabedateien angegeben.",
    tool_not_built: "Dieses Werkzeug ist noch nicht gebaut.",
    images_needs_one: "PDF in Bilder umwandeln benötigt eine Eingabedatei.",
    images_needs_exactly_one: "PDF in Bilder umwandeln benötigt genau eine Eingabedatei.",
    svg_not_built: "PDF in SVG umwandeln ist noch nicht gebaut — dafür ist ein Vektor-Exportpfad nötig.",
    pdf_to_text_needs_one: "PDF in Text umwandeln benötigt eine Eingabedatei.",
    pdf_to_text_needs_exactly_one: "PDF in Text umwandeln benötigt genau eine Eingabedatei.",
    compress_needs_one: "Komprimieren benötigt eine Eingabedatei.",
    compress_needs_exactly_one: "Komprimieren benötigt genau eine Eingabedatei.",
    ocr_needs_one: "OCR benötigt eine Eingabedatei.",
    ocr_needs_exactly_one: "OCR benötigt genau eine Eingabedatei.",
    protect_needs_one: "Schützen benötigt eine Eingabedatei.",
    protect_needs_exactly_one: "Schützen benötigt genau eine Eingabedatei.",
    enter_protect_password: "Geben Sie ein Passwort ein, um diese Datei zu schützen.",
    already_protected: "Diese Datei ist bereits geschützt. Geben Sie zuerst das aktuelle Passwort ein.",
    unlock_needs_one: "Entsperren benötigt eine Eingabedatei.",
    unlock_needs_exactly_one: "Entsperren benötigt genau eine Eingabedatei.",
    enter_unlock_password: "Geben Sie das aktuelle Passwort ein, um diese Datei zu entsperren.",
    split_needs_one: "Aufteilen benötigt eine Eingabedatei.",
    split_needs_exactly_one: "Aufteilen benötigt genau eine Eingabedatei.",
    image_convert_failed: "\"{}\" konnte nicht umgewandelt werden ({}).",
    compress_note: "Von {} Byte auf {} Byte komprimiert ({} % kleiner).",
    ocr_none_needed: "Keine Seite musste erkannt werden — jede Seite enthält bereits Text.",
    protect_note: "Die Ausgabe ist passwortgeschützt ({}).",
    unlock_note: "Die Ausgabe ist nicht mehr passwortgeschützt.",
};

/// The job string table for a language.
pub fn job_strings(lang: Language) -> &'static JobStrings {
    match lang {
        Language::English => &JOB_EN,
        Language::Arabic => &JOB_AR,
        Language::German => &JOB_DE,
    }
}

/// Substitute `{}` placeholders in a template with `values`, in
/// order. Splitting on the placeholder (instead of `replacen`) keeps
/// a value that itself contains `{}` — e.g. a file name — from being
/// re-substituted. Templates come from [`job_strings`]; a template
/// with fewer placeholders than values keeps its tail, a template
/// with more keeps the leftover `{}`s (both are table bugs the
/// completeness test guards against by construction, not runtime
/// states the runner must handle).
fn fill(template: &'static str, values: &[&str]) -> String {
    let mut out = String::new();
    let mut rest = template;
    for value in values {
        match rest.split_once("{}") {
            Some((before, after)) => {
                out.push_str(before);
                out.push_str(value);
                rest = after;
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// `map_error` templates, formatted (one function per template so
/// callers never touch the raw `{}`s).
pub fn job_not_pdf(lang: Language, name: &str) -> String {
    fill(job_strings(lang).not_pdf, &[name])
}
pub fn job_unparseable(lang: Language, name: &str) -> String {
    fill(job_strings(lang).unparseable, &[name])
}
pub fn job_encrypted_no_password(lang: Language, name: &str) -> String {
    fill(job_strings(lang).encrypted_no_password, &[name])
}
pub fn job_not_protected(lang: Language, name: &str) -> String {
    fill(job_strings(lang).not_protected, &[name])
}
pub fn job_engine_unavailable(lang: Language, detail: &str) -> String {
    fill(job_strings(lang).engine_unavailable, &[detail])
}
pub fn job_wrong_password(lang: Language, name: &str) -> String {
    fill(job_strings(lang).wrong_password, &[name])
}
pub fn job_empty_document(lang: Language, name: &str) -> String {
    fill(job_strings(lang).empty_document, &[name])
}
pub fn job_io_error(lang: Language, reason: &str) -> String {
    fill(job_strings(lang).io_error, &[reason])
}
pub fn job_process_file_failed(lang: Language, name: &str) -> String {
    fill(job_strings(lang).process_file_failed, &[name])
}
pub fn job_could_not_read_file(lang: Language, name: &str) -> String {
    fill(job_strings(lang).could_not_read_file, &[name])
}
pub fn job_could_not_write_file(lang: Language, name: &str, reason: &str) -> String {
    fill(job_strings(lang).could_not_write_file, &[name, reason])
}
pub fn job_image_convert_failed(lang: Language, name: &str, reason: &str) -> String {
    fill(job_strings(lang).image_convert_failed, &[name, reason])
}
pub fn job_compress_note(
    lang: Language,
    input_size: u64,
    output_size: u64,
    reduction: u64,
) -> String {
    fill(
        job_strings(lang).compress_note,
        &[
            &input_size.to_string(),
            &output_size.to_string(),
            &reduction.to_string(),
        ],
    )
}
pub fn job_protect_note(lang: Language, strength: &str) -> String {
    fill(job_strings(lang).protect_note, &[strength])
}

/// PDF-to-Text result note: which pages had no text layer, as ONE
/// sentence per language (arch §6.3: never join translated fragments
/// in code order — the old code assembled "Page/Pages + has/have +
/// it/them" from fragments). `pages` are 1-based page numbers.
pub fn job_textless_note(lang: Language, pages: &[u32]) -> String {
    let list = pages
        .iter()
        .map(|p| p.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    match lang {
        Language::English => {
            if pages.len() == 1 {
                format!(
                    "Page {list} has no text (scanned or blank page) — nothing was extracted from it."
                )
            } else {
                format!(
                    "Pages {list} have no text (scanned or blank page) — nothing was extracted from them."
                )
            }
        }
        Language::Arabic => {
            if pages.len() == 1 {
                format!("الصفحة {list} لا تحتوي على نص (صفحة ممسوحة أو فارغة) — لم يُستخرج منها شيء.")
            } else {
                format!(
                    "الصفحات {list} لا تحتوي على نص (صفحات ممسوحة أو فارغة) — لم يُستخرج منها شيء."
                )
            }
        }
        Language::German => {
            if pages.len() == 1 {
                format!(
                    "Seite {list} enthält keinen Text (gescannte oder leere Seite) — es wurde nichts daraus entnommen."
                )
            } else {
                format!(
                    "Die Seiten {list} enthalten keinen Text (gescannte oder leere Seiten) — es wurde nichts daraus entnommen."
                )
            }
        }
    }
}

/// OCR result note, first sentence: how many pages gained a hidden
/// text layer. Arabic has a dual form (1 / 2 / 3+).
pub fn job_ocr_added_note(lang: Language, n: usize) -> String {
    match lang {
        Language::English => {
            if n == 1 {
                "OCR added a hidden text layer to 1 page.".to_string()
            } else {
                format!("OCR added a hidden text layer to {n} pages.")
            }
        }
        Language::Arabic => match n {
            1 => "أضاف التعرف الضوئي طبقة نص مخفية إلى صفحة واحدة.".to_string(),
            2 => "أضاف التعرف الضوئي طبقة نص مخفية إلى صفحتين.".to_string(),
            _ => format!("أضاف التعرف الضوئي طبقة نص مخفية إلى {n} صفحات."),
        },
        Language::German => {
            if n == 1 {
                "OCR hat einer Seite eine verborgene Textebene hinzugefügt.".to_string()
            } else {
                format!("OCR hat {n} Seiten eine verborgene Textebene hinzugefügt.")
            }
        }
    }
}

/// OCR result note: how many pages already had text and were left
/// unchanged. Arabic has a dual form (1 / 2 / 3+).
pub fn job_ocr_skipped_note(lang: Language, n: usize) -> String {
    match lang {
        Language::English => {
            if n == 1 {
                "1 page already had text and was left unchanged.".to_string()
            } else {
                format!("{n} pages already had text and were left unchanged.")
            }
        }
        Language::Arabic => match n {
            1 => "صفحة واحدة كانت تحتوي على نص بالفعل وبقيت دون تغيير.".to_string(),
            2 => "صفحتان كانتا تحتويان على نص بالفعل وبقيتا دون تغيير.".to_string(),
            _ => format!("{n} صفحات كانت تحتوي على نص بالفعل وبقيت دون تغيير."),
        },
        Language::German => {
            if n == 1 {
                "Eine Seite enthielt bereits Text und blieb unverändert.".to_string()
            } else {
                format!("{n} Seiten enthielten bereits Text und blieben unverändert.")
            }
        }
    }
}

/// OCR result note: how many pages could not be recognised and were
/// copied unchanged. Arabic has a dual form (1 / 2 / 3+).
pub fn job_ocr_failed_note(lang: Language, n: usize) -> String {
    match lang {
        Language::English => {
            if n == 1 {
                "1 page could not be recognized and was copied unchanged.".to_string()
            } else {
                format!("{n} pages could not be recognized and were copied unchanged.")
            }
        }
        Language::Arabic => match n {
            1 => "تعذّر التعرف على صفحة واحدة ونُسخت دون تغيير.".to_string(),
            2 => "تعذّر التعرف على صفحتين ونُسختا دون تغيير.".to_string(),
            _ => format!("تعذّر التعرف على {n} صفحات ونُسخت دون تغيير."),
        },
        Language::German => {
            if n == 1 {
                "Eine Seite konnte nicht erkannt werden und wurde unverändert kopiert.".to_string()
            } else {
                format!("{n} Seiten konnten nicht erkannt werden und wurden unverändert kopiert.")
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Fonts (spike C — the gating question)
// ---------------------------------------------------------------------------

/// System path of the Arabic-capable font used by this spike.
///
/// Noto Naskh Arabic, Regular — SIL Open Font License 1.1
/// (Google Fonts / github.com/google/fonts, `NotoNaskhArabic-Regular.ttf`).
/// On this VM it is the system-installed copy; the shipping plan (see
/// docs/spike-c-egui-rtl.md §5) is to bundle this file, not to rely on a
/// system font being present.
pub const ARABIC_FONT_PATH: &str =
    "/usr/share/fonts/truetype/noto/NotoNaskhArabic-Regular.ttf";
pub const ARABIC_FONT_NAME: &str = "Noto Naskh Arabic";

/// Read the spike's Arabic font bytes, if the file is present.
pub fn load_arabic_font_bytes() -> Option<Vec<u8>> {
    std::fs::read(ARABIC_FONT_PATH).ok()
}

/// Result of [`install_spike_fonts`], for the report and the tests.
#[derive(Debug, Clone)]
pub struct FontReport {
    pub arabic_font_found: bool,
    pub arabic_font_path: &'static str,
    pub arabic_font_bytes: usize,
}

/// Install the spike's fonts on an egui context.
///
/// Adds Noto Naskh Arabic to the END of the Proportional family, after
/// the default "Ubuntu-Light": egui resolves each grapheme cluster to
/// the first family font that has a glyph for it, so Latin text keeps
/// using Ubuntu-Light and only Arabic (and other Naskh-covered)
/// clusters fall through to Naskh.
///
/// This does NOT touch the missing-glyph policy, deliberately: the
/// production app sets `MissingGlyphPolicy::Tofu` explicitly in
/// `main.rs`, while the kittest harness keeps its own strict default
/// (Panic — `egui_kittest-0.37.0/src/builder.rs`), so a missing glyph
/// in a test fails loudly instead of rendering silent tofu. (That
/// harness default is also the correction of spike E §6.2: eframe/egui's
/// own default is already Tofu — the panic spike E hit came from the
/// harness, not from the app. A missing glyph in the shipped app is
/// therefore a tofu box, not a crash — still a defect, just not a crash.)
///
/// Call this in the eframe creation closure (and in the kittest harness
/// closure) before the first frame. Safe to call when the font file is
/// absent: the report says so and the app keeps the default fonts.
pub fn install_spike_fonts(ctx: &egui::Context) -> FontReport {
    match load_arabic_font_bytes() {
        Some(bytes) => {
            let n = bytes.len();
            let mut defs = egui::FontDefinitions::default();
            defs.font_data.insert(
                ARABIC_FONT_NAME.to_owned(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            defs.families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .push(ARABIC_FONT_NAME.to_owned());
            ctx.set_fonts(defs);
            FontReport {
                arabic_font_found: true,
                arabic_font_path: ARABIC_FONT_PATH,
                arabic_font_bytes: n,
            }
        }
        None => FontReport {
            arabic_font_found: false,
            arabic_font_path: ARABIC_FONT_PATH,
            arabic_font_bytes: 0,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_LANGS: [Language; 3] = [Language::English, Language::Arabic, Language::German];

    /// M11f: every registry tool has a complete, non-empty translation
    /// in every language, and the English row matches the registry's
    /// own wording field for field (so the table cannot drift from
    /// the registry it translates).
    #[test]
    fn registry_table_complete_for_all_tools() {
        assert_eq!(crate::registry::TOOLS.len(), 22);
        for tool in crate::registry::TOOLS {
            for lang in ALL_LANGS {
                let text = tool_text(lang, tool.id)
                    .unwrap_or_else(|| panic!("{:?}: no ToolText for {}", lang, tool.id));
                for (field, value) in [
                    ("name", text.name),
                    ("one_line", text.one_line),
                    ("task_sentence", text.task_sentence),
                    ("run_label", text.run_label),
                ] {
                    assert!(
                        !value.trim().is_empty(),
                        "{:?} {}: empty {field}",
                        lang,
                        tool.id
                    );
                }
                if lang == Language::English {
                    assert_eq!(text.name, tool.name, "{}: name drift", tool.id);
                    assert_eq!(text.one_line, tool.one_line, "{}: one_line drift", tool.id);
                    assert_eq!(
                        text.task_sentence, tool.task_sentence,
                        "{}: task_sentence drift",
                        tool.id
                    );
                    assert_eq!(
                        text.run_label, tool.run_label,
                        "{}: run_label drift",
                        tool.id
                    );
                }
            }
        }
        // Tool ids in the table are exactly the registry ids, in the
        // same order, with no duplicates.
        for lang in ALL_LANGS {
            let ids: Vec<&str> = registry_strings(lang)
                .tools
                .iter()
                .map(|(id, _)| *id)
                .collect();
            let expected: Vec<&str> = crate::registry::TOOLS.iter().map(|t| t.id).collect();
            assert_eq!(ids, expected, "{lang:?}: tool table ids != registry");
        }
        // tool_display / run_label now cover all 22 tools.
        for tool in crate::registry::TOOLS {
            for lang in ALL_LANGS {
                assert!(
                    tool_display(lang, tool.id).is_some(),
                    "{lang:?} {}",
                    tool.id
                );
                assert!(run_label(lang, tool.id).is_some(), "{lang:?} {}", tool.id);
            }
        }
        assert!(tool_text(Language::English, "T-XXX-99").is_none());
        assert!(tool_display(Language::English, "T-XXX-99").is_none());
        assert!(run_label(Language::English, "T-XXX-99").is_none());
    }

    /// M11f: the six spike translations are reused verbatim — the
    /// popular tools render exactly as they did before M11f.
    #[test]
    fn popular_tools_keep_spike_translations() {
        let cases = [
            (
                "T-ORG-01",
                Language::Arabic,
                "دمج PDF",
                "اجمع عدة ملفات PDF في مستند واحد بالترتيب الذي تختاره.",
            ),
            (
                "T-CMP-01",
                Language::German,
                "PDF-Datei komprimieren",
                "Verkleinern Sie eine PDF-Datei, damit sie sich leichter versenden oder speichern lässt.",
            ),
            (
                "T-CFP-07",
                Language::Arabic,
                "PDF إلى Word",
                "حوّل ملف PDF إلى مستند Word قابل للتحرير.",
            ),
        ];
        for (id, lang, name, one_line) in cases {
            let (got_name, got_one_line) = tool_display(lang, id).unwrap();
            assert_eq!(got_name, name, "{lang:?} {id}");
            assert_eq!(got_one_line, one_line, "{lang:?} {id}");
        }
    }

    /// M11f: every category and every palette heading has a
    /// non-empty translation in every language.
    #[test]
    fn categories_and_headings_complete() {
        for category in crate::registry::CATEGORIES {
            for lang in ALL_LANGS {
                let name = category_name(lang, category)
                    .unwrap_or_else(|| panic!("{lang:?}: no category for {category}"));
                assert!(
                    !name.trim().is_empty(),
                    "{lang:?}: empty category {category}"
                );
            }
        }
        assert!(category_name(Language::English, "No Such Category").is_none());
        for heading in [
            "to PDF",
            "from PDF",
            "Favourites",
            "Recently used",
            "Most Popular",
        ] {
            for lang in ALL_LANGS {
                let got = palette_heading(lang, heading)
                    .unwrap_or_else(|| panic!("{lang:?}: no heading for {heading}"));
                assert!(!got.trim().is_empty(), "{lang:?}: empty heading {heading}");
            }
        }
        assert!(palette_heading(Language::English, "No Such Heading").is_none());
        // The English headings are exactly the registry's own strings.
        assert_eq!(palette_heading(Language::English, "to PDF"), Some("to PDF"));
        assert_eq!(
            palette_heading(Language::English, "Most Popular"),
            Some("Most Popular")
        );
    }

    /// M11f: both dialog filter labels are translated in every language.
    #[test]
    fn dialog_filter_labels_complete() {
        for lang in ALL_LANGS {
            let (pdf, all) = dialog_filter_labels(lang);
            assert!(!pdf.trim().is_empty(), "{lang:?}: empty PDF filter label");
            assert!(!all.trim().is_empty(), "{lang:?}: empty All filter label");
            assert_ne!(pdf, all, "{lang:?}: filter labels must differ");
        }
        assert_eq!(
            dialog_filter_labels(Language::English),
            ("PDF files", "All files")
        );
    }

    /// M11f: every job message template is present and non-empty in
    /// every language, and the English row is exactly the wording
    /// `job.rs` used before M11f.
    #[test]
    fn job_table_complete() {
        fn fields(t: &JobStrings) -> [(&'static str, &'static str); 38] {
            [
                ("not_pdf", t.not_pdf),
                ("unparseable", t.unparseable),
                ("encrypted_no_password", t.encrypted_no_password),
                ("not_protected", t.not_protected),
                ("engine_unavailable", t.engine_unavailable),
                ("wrong_password", t.wrong_password),
                ("empty_document", t.empty_document),
                ("io_error", t.io_error),
                ("process_failed", t.process_failed),
                ("job_cancelled", t.job_cancelled),
                ("process_file_failed", t.process_file_failed),
                ("could_not_read_file", t.could_not_read_file),
                ("could_not_write_file", t.could_not_write_file),
                ("no_inputs", t.no_inputs),
                ("tool_not_built", t.tool_not_built),
                ("images_needs_one", t.images_needs_one),
                ("images_needs_exactly_one", t.images_needs_exactly_one),
                ("svg_not_built", t.svg_not_built),
                ("pdf_to_text_needs_one", t.pdf_to_text_needs_one),
                (
                    "pdf_to_text_needs_exactly_one",
                    t.pdf_to_text_needs_exactly_one,
                ),
                ("compress_needs_one", t.compress_needs_one),
                ("compress_needs_exactly_one", t.compress_needs_exactly_one),
                ("ocr_needs_one", t.ocr_needs_one),
                ("ocr_needs_exactly_one", t.ocr_needs_exactly_one),
                ("protect_needs_one", t.protect_needs_one),
                ("protect_needs_exactly_one", t.protect_needs_exactly_one),
                ("enter_protect_password", t.enter_protect_password),
                ("already_protected", t.already_protected),
                ("unlock_needs_one", t.unlock_needs_one),
                ("unlock_needs_exactly_one", t.unlock_needs_exactly_one),
                ("enter_unlock_password", t.enter_unlock_password),
                ("split_needs_one", t.split_needs_one),
                ("split_needs_exactly_one", t.split_needs_exactly_one),
                ("image_convert_failed", t.image_convert_failed),
                ("compress_note", t.compress_note),
                ("ocr_none_needed", t.ocr_none_needed),
                ("protect_note", t.protect_note),
                ("unlock_note", t.unlock_note),
            ]
        }
        for lang in ALL_LANGS {
            for (field, value) in fields(job_strings(lang)) {
                assert!(
                    !value.trim().is_empty(),
                    "{lang:?}: empty job field {field}"
                );
            }
        }
        // Spot-check the English row against the pre-M11f wording.
        let en = job_strings(Language::English);
        assert_eq!(en.not_pdf, "\"{}\" is not a PDF file.");
        assert_eq!(en.no_inputs, "No input files were provided.");
        assert_eq!(
            en.split_needs_exactly_one,
            "Split needs exactly one input file."
        );
        assert_eq!(
            en.compress_note,
            "Compressed from {} bytes to {} bytes ({}% smaller)."
        );
        assert_eq!(
            en.ocr_none_needed,
            "No page needed recognition — every page already has text."
        );
        // The Arabic and German rows must actually differ from the
        // English row (a copy-paste of the English text would pass
        // the non-empty check but is not a translation).
        for lang in [Language::Arabic, Language::German] {
            let other = job_strings(lang);
            for (field, en_value) in fields(en) {
                let other_value = fields(other)
                    .into_iter()
                    .find(|(f, _)| *f == field)
                    .unwrap()
                    .1;
                assert_ne!(
                    other_value, en_value,
                    "{lang:?}: job field {field} is still English"
                );
            }
            for (id, _) in registry_strings(lang).tools {
                let text = tool_text(lang, id).unwrap();
                let en_text = tool_text(Language::English, id).unwrap();
                assert_ne!(text.name, en_text.name, "{lang:?} {id}: name still English");
                assert_ne!(
                    text.one_line, en_text.one_line,
                    "{lang:?} {id}: one_line still English"
                );
            }
        }
    }

    /// M11f: the plural-sensitive note sentences are whole sentences
    /// in every language (singular / plural, plus Arabic dual).
    #[test]
    fn job_note_sentences_plural_forms() {
        assert_eq!(
            job_textless_note(Language::English, &[4]),
            "Page 4 has no text (scanned or blank page) — nothing was extracted from it."
        );
        assert_eq!(
            job_textless_note(Language::English, &[4, 5]),
            "Pages 4, 5 have no text (scanned or blank page) — nothing was extracted from them."
        );
        assert_eq!(
            job_textless_note(Language::Arabic, &[4]),
            "الصفحة 4 لا تحتوي على نص (صفحة ممسوحة أو فارغة) — لم يُستخرج منها شيء."
        );
        assert_eq!(
            job_textless_note(Language::German, &[4, 5]),
            "Die Seiten 4, 5 enthalten keinen Text (gescannte oder leere Seiten) — es wurde nichts daraus entnommen."
        );
        assert_eq!(
            job_ocr_added_note(Language::English, 1),
            "OCR added a hidden text layer to 1 page."
        );
        assert_eq!(
            job_ocr_added_note(Language::English, 3),
            "OCR added a hidden text layer to 3 pages."
        );
        // Arabic dual (2) differs from both singular (1) and plural (3+).
        assert_eq!(
            job_ocr_added_note(Language::Arabic, 1),
            "أضاف التعرف الضوئي طبقة نص مخفية إلى صفحة واحدة."
        );
        assert_eq!(
            job_ocr_added_note(Language::Arabic, 2),
            "أضاف التعرف الضوئي طبقة نص مخفية إلى صفحتين."
        );
        assert_eq!(
            job_ocr_added_note(Language::Arabic, 3),
            "أضاف التعرف الضوئي طبقة نص مخفية إلى 3 صفحات."
        );
        assert_eq!(
            job_ocr_skipped_note(Language::German, 1),
            "Eine Seite enthielt bereits Text und blieb unverändert."
        );
        assert_eq!(
            job_ocr_skipped_note(Language::German, 2),
            "2 Seiten enthielten bereits Text und blieben unverändert."
        );
        assert_eq!(
            job_ocr_failed_note(Language::Arabic, 2),
            "تعذّر التعرف على صفحتين ونُسختا دون تغيير."
        );
        assert_eq!(
            job_ocr_failed_note(Language::German, 1),
            "Eine Seite konnte nicht erkannt werden und wurde unverändert kopiert."
        );
    }
}
