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
    no_options: "This tool has no extra options — the defaults already give a good result.",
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
    no_options: "لا خيارات إضافية لهذه الأداة — الإعدادات الافتراضية تعطي نتيجة جيدة.",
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
    no_options: "Dieses Werkzeug hat keine weiteren Optionen — die Standardeinstellungen liefern bereits ein gutes Ergebnis.",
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
/// M11f: every registry tool is localised (all 28), not just the six
/// Most Popular ones of the spike. Returns `None` for an unknown id;
/// callers fall back to the registry's English name/one-line.
pub fn tool_display(lang: Language, tool_id: &str) -> Option<(&'static str, &'static str)> {
    tool_text(lang, tool_id).map(|t| (t.name, t.one_line))
}

/// Localised Run-button label for a tool page.
///
/// M11f: every registry tool is localised (all 28). Returns `None`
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

/// Localised registry strings: all 49 tools plus the palette
/// headings that are not already in [`Strings`]. Category names
/// reuse `Strings.categories` (same order as
/// `registry::CATEGORIES`) and the "Most Popular" heading reuses
/// `Strings.popular_heading`, so they are not duplicated here.
pub struct RegistryStrings {
    /// (tool id, localised text) for all 49 registry tools, in
    /// registry order.
    pub tools: [(&'static str, ToolText); 49],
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
        // M23: target-size variants (T-CMP-02..06); M24 adds T-CMP-07.
        (
            "T-CMP-02",
            ToolText {
                name: "Compress to 100 KB",
                one_line: "Shrink a PDF to about 100 KB.",
                task_sentence: "Shrink a PDF to about 100 KB",
                run_label: "Compress to 100 KB",
            },
        ),
        (
            "T-CMP-03",
            ToolText {
                name: "Compress to 200 KB",
                one_line: "Shrink a PDF to about 200 KB.",
                task_sentence: "Shrink a PDF to about 200 KB",
                run_label: "Compress to 200 KB",
            },
        ),
        (
            "T-CMP-04",
            ToolText {
                name: "Compress to 500 KB",
                one_line: "Shrink a PDF to about 500 KB.",
                task_sentence: "Shrink a PDF to about 500 KB",
                run_label: "Compress to 500 KB",
            },
        ),
        (
            "T-CMP-05",
            ToolText {
                name: "Compress to 1 MB",
                one_line: "Shrink a PDF to about 1 MB.",
                task_sentence: "Shrink a PDF to about 1 MB",
                run_label: "Compress to 1 MB",
            },
        ),
        (
            "T-CMP-06",
            ToolText {
                name: "Compress to 2 MB",
                one_line: "Shrink a PDF to about 2 MB.",
                task_sentence: "Shrink a PDF to about 2 MB",
                run_label: "Compress to 2 MB",
            },
        ),
        // M24: T-CMP-07 Compress for Email (target 10 MB, U-1 resolved).
        (
            "T-CMP-07",
            ToolText {
                name: "Compress for Email",
                one_line: "Shrink a PDF to about 10 MB so it fits in an email attachment.",
                task_sentence: "Shrink a PDF so it fits in an email",
                run_label: "Compress for Email",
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
                run_label: "Edit PDF",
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
            "T-SEC-08",
            ToolText {
                name: "Digital Signature",
                one_line: "Sign a PDF with your own X.509 certificate so anyone can check who signed it and whether it changed since.",
                task_sentence: "Sign a PDF with a certificate",
                run_label: "Sign with Certificate",
            },
        ),
        (
            "T-SEC-09",
            ToolText {
                name: "Validate Signature",
                one_line: "Check a PDF's digital signatures: who signed it, whether it changed since, and whether the certificate was valid then.",
                task_sentence: "Check a PDF's digital signatures",
                run_label: "Validate Signature",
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
        (
            "T-EDT-04",
            ToolText {
                name: "Watermark PDF",
                one_line: "Stamp text or an image across the pages of a PDF.",
                task_sentence: "Add a watermark to a PDF",
                run_label: "Add Watermark",
            },
        ),
        (
            "T-ORG-25",
            ToolText {
                name: "Page Numbers",
                one_line: "Stamp page numbers onto the pages of a PDF.",
                task_sentence: "Add page numbers to a PDF",
                run_label: "Add Page Numbers",
            },
        ),
        (
            "T-ORG-06",
            ToolText {
                name: "Delete Pages",
                one_line: "Remove chosen pages from a PDF and keep the rest.",
                task_sentence: "Delete pages from a PDF",
                run_label: "Delete Pages",
            },
        ),
        (
            "T-ORG-05",
            ToolText {
                name: "Extract Pages",
                one_line: "Save selected pages of a PDF as new files.",
                task_sentence: "Extract pages from a PDF",
                run_label: "Extract Pages",
            },
        ),
        (
            "T-EDT-03",
            ToolText {
                name: "Crop PDF",
                one_line: "Trim the margins of a PDF's pages.",
                task_sentence: "Crop the margins of a PDF",
                run_label: "Crop PDF",
            },
        ),
        (
            "T-EDT-06",
            ToolText {
                name: "Header & Footer",
                one_line: "Add repeated header and footer text to the pages of a PDF.",
                task_sentence: "Add a header and footer to a PDF",
                run_label: "Add Header & Footer",
            },
        ),
        (
            "T-CFP-08",
            ToolText {
                name: "PDF to Excel",
                one_line: "Turn a PDF into an Excel spreadsheet.",
                task_sentence: "Turn a PDF into Excel",
                run_label: "Convert to Excel",
            },
        ),
        (
            "T-CFP-16",
            ToolText {
                name: "PDF to PowerPoint",
                one_line: "Turn a PDF into an editable PowerPoint presentation.",
                task_sentence: "Turn a PDF into PowerPoint",
                run_label: "Convert to PowerPoint",
            },
        ),
        (
            "T-C2P-02",
            ToolText {
                name: "Excel to PDF",
                one_line: "Turn an Excel spreadsheet into a PDF.",
                task_sentence: "Turn Excel into a PDF",
                run_label: "Convert to PDF",
            },
        ),
        (
            "T-C2P-03",
            ToolText {
                name: "PowerPoint to PDF",
                one_line: "Turn a PowerPoint presentation into a PDF.",
                task_sentence: "Turn PowerPoint into a PDF",
                run_label: "Convert to PDF",
            },
        ),
        (
            "T-CMP-08",
            ToolText {
                name: "PDF to PDF/A",
                one_line: "Save a PDF as a PDF/A archive file.",
                task_sentence: "Save a PDF as PDF/A",
                run_label: "Convert to PDF/A",
            },
        ),
        (
            "T-C2P-34",
            ToolText {
                name: "HTML to PDF",
                one_line: "Turn a web page or HTML file into a PDF.",
                task_sentence: "Turn HTML into a PDF",
                run_label: "Convert to PDF",
            },
        ),
        (
            "T-SEC-11",
            ToolText {
                name: "Redact PDF",
                one_line: "Black out sensitive text and images — removed for good, not just covered.",
                task_sentence: "Redact sensitive parts of a PDF",
                run_label: "Redact PDF",
            },
        ),
        (
            "T-CMP-13",
            ToolText {
                name: "Repair PDF",
                one_line: "Recover a damaged PDF so it opens again.",
                task_sentence: "Repair a damaged PDF",
                run_label: "Repair PDF",
            },
        ),
        (
            "T-VEW-02",
            ToolText {
                name: "Compare PDFs",
                one_line: "Show what changed between two versions of a PDF.",
                task_sentence: "Compare two PDFs",
                run_label: "Compare PDFs",
            },
        ),
        (
            "T-C2P-35",
            ToolText {
                name: "Scan to PDF",
                one_line: "Turn scanned pages and photos into a PDF.",
                task_sentence: "Scan pages into a PDF",
                run_label: "Convert to PDF",
            },
        ),
        (
            "T-ORG-07",
            ToolText {
                name: "Add Blank Page",
                one_line: "Add a blank page at the end of a PDF, the same size as the last page.",
                task_sentence: "Add a blank page to a PDF",
                run_label: "Add Blank Page",
            },
        ),
        (
            "T-ORG-08",
            ToolText {
                name: "Reverse Pages",
                one_line: "Flip the order of all pages in a PDF.",
                task_sentence: "Reverse the pages of a PDF",
                run_label: "Reverse Pages",
            },
        ),
        (
            "T-ORG-11",
            ToolText {
                name: "Alternate & Mix",
                one_line: "Weave pages from two or more PDFs together in turn.",
                task_sentence: "Mix pages from PDFs in turn",
                run_label: "Alternate & Mix",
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
        // M23: target-size variants (T-CMP-02..06); M24 adds T-CMP-07.
        (
            "T-CMP-02",
            ToolText {
                name: "ضغط إلى 100 كيلوبايت",
                one_line: "قلّص ملف PDF إلى نحو 100 كيلوبايت.",
                task_sentence: "قلّص ملف PDF إلى نحو 100 كيلوبايت",
                run_label: "ضغط إلى 100 كيلوبايت",
            },
        ),
        (
            "T-CMP-03",
            ToolText {
                name: "ضغط إلى 200 كيلوبايت",
                one_line: "قلّص ملف PDF إلى نحو 200 كيلوبايت.",
                task_sentence: "قلّص ملف PDF إلى نحو 200 كيلوبايت",
                run_label: "ضغط إلى 200 كيلوبايت",
            },
        ),
        (
            "T-CMP-04",
            ToolText {
                name: "ضغط إلى 500 كيلوبايت",
                one_line: "قلّص ملف PDF إلى نحو 500 كيلوبايت.",
                task_sentence: "قلّص ملف PDF إلى نحو 500 كيلوبايت",
                run_label: "ضغط إلى 500 كيلوبايت",
            },
        ),
        (
            "T-CMP-05",
            ToolText {
                name: "ضغط إلى 1 ميغابايت",
                one_line: "قلّص ملف PDF إلى نحو 1 ميغابايت.",
                task_sentence: "قلّص ملف PDF إلى نحو 1 ميغابايت",
                run_label: "ضغط إلى 1 ميغابايت",
            },
        ),
        (
            "T-CMP-06",
            ToolText {
                name: "ضغط إلى 2 ميغابايت",
                one_line: "قلّص ملف PDF إلى نحو 2 ميغابايت.",
                task_sentence: "قلّص ملف PDF إلى نحو 2 ميغابايت",
                run_label: "ضغط إلى 2 ميغابايت",
            },
        ),
        // M24: T-CMP-07 Compress for Email (target 10 MB, U-1 resolved).
        (
            "T-CMP-07",
            ToolText {
                name: "ضغط للبريد الإلكتروني",
                one_line: "قلّص ملف PDF إلى نحو 10 ميغابايت ليتسع في مرفق بريد إلكتروني.",
                task_sentence: "قلّص ملف PDF ليتسع في بريد إلكتروني",
                run_label: "ضغط للبريد الإلكتروني",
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
                run_label: "تحرير PDF",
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
            "T-SEC-08",
            ToolText {
                name: "التوقيع الرقمي",
                one_line: "وقّع ملف PDF بشهادتك X.509 الخاصة ليتمكن أي شخص من التحقق من هوية الموقّع وما إذا كان الملف قد تغيّر منذ ذلك الحين.",
                task_sentence: "وقّع ملف PDF بشهادة",
                run_label: "التوقيع بالشهادة",
            },
        ),
        (
            "T-SEC-09",
            ToolText {
                name: "التحقق من التوقيع",
                one_line: "تحقق من التوقيعات الرقمية في ملف PDF: من وقّعه، وما إذا كان قد تغيّر منذ ذلك الحين، وما إذا كانت الشهادة صالحة آنذاك.",
                task_sentence: "تحقق من التوقيعات الرقمية في ملف PDF",
                run_label: "التحقق من التوقيع",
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
        (
            "T-EDT-04",
            ToolText {
                name: "علامة مائية",
                one_line: "اختم نصًا أو صورة على صفحات ملف PDF.",
                task_sentence: "أضف علامة مائية إلى ملف PDF",
                run_label: "أضف علامة مائية",
            },
        ),
        (
            "T-ORG-25",
            ToolText {
                name: "أرقام الصفحات",
                one_line: "اختم أرقام الصفحات على صفحات ملف PDF.",
                task_sentence: "أضف أرقام الصفحات إلى ملف PDF",
                run_label: "أضف أرقام الصفحات",
            },
        ),
        (
            "T-ORG-06",
            ToolText {
                name: "حذف الصفحات",
                one_line: "احذف الصفحات المختارة من ملف PDF واحتفظ بالباقي.",
                task_sentence: "احذف صفحات من ملف PDF",
                run_label: "احذف الصفحات",
            },
        ),
        (
            "T-ORG-05",
            ToolText {
                name: "استخراج الصفحات",
                one_line: "احفظ الصفحات المحددة من ملف PDF كملفات جديدة.",
                task_sentence: "استخرج صفحات من ملف PDF",
                run_label: "استخرج الصفحات",
            },
        ),
        (
            "T-EDT-03",
            ToolText {
                name: "قصّ PDF",
                one_line: "قلّم هوامش صفحات ملف PDF.",
                task_sentence: "قصّ هوامش ملف PDF",
                run_label: "قصّ PDF",
            },
        ),
        (
            "T-EDT-06",
            ToolText {
                name: "الترويسة والتذييل",
                one_line: "أضف نص ترويسة وتذييل مكررًا إلى صفحات ملف PDF.",
                task_sentence: "أضف ترويسة وتذييلًا إلى ملف PDF",
                run_label: "أضف الترويسة والتذييل",
            },
        ),
        (
            "T-CFP-08",
            ToolText {
                name: "PDF إلى Excel",
                one_line: "حوّل ملف PDF إلى جدول بيانات Excel.",
                task_sentence: "حوّل PDF إلى Excel",
                run_label: "تحويل إلى Excel",
            },
        ),
        (
            "T-CFP-16",
            ToolText {
                name: "PDF إلى PowerPoint",
                one_line: "حوّل ملف PDF إلى عرض PowerPoint تقديمي قابل للتحرير.",
                task_sentence: "حوّل PDF إلى PowerPoint",
                run_label: "تحويل إلى PowerPoint",
            },
        ),
        (
            "T-C2P-02",
            ToolText {
                name: "Excel إلى PDF",
                one_line: "حوّل جدول بيانات Excel إلى ملف PDF.",
                task_sentence: "حوّل Excel إلى PDF",
                run_label: "تحويل إلى PDF",
            },
        ),
        (
            "T-C2P-03",
            ToolText {
                name: "PowerPoint إلى PDF",
                one_line: "حوّل عرض PowerPoint تقديمي إلى ملف PDF.",
                task_sentence: "حوّل PowerPoint إلى PDF",
                run_label: "تحويل إلى PDF",
            },
        ),
        (
            "T-CMP-08",
            ToolText {
                name: "PDF إلى PDF/A",
                one_line: "احفظ ملف PDF كملف أرشيف PDF/A.",
                task_sentence: "احفظ PDF بتنسيق PDF/A",
                run_label: "تحويل إلى PDF/A",
            },
        ),
        (
            "T-C2P-34",
            ToolText {
                name: "HTML إلى PDF",
                one_line: "حوّل صفحة ويب أو ملف HTML إلى ملف PDF.",
                task_sentence: "حوّل HTML إلى PDF",
                run_label: "تحويل إلى PDF",
            },
        ),
        (
            "T-SEC-11",
            ToolText {
                name: "حجب PDF",
                one_line: "احجب النصوص والصور الحساسة — تُزال نهائياً ولا تُغطى فقط.",
                task_sentence: "احجب الأجزاء الحساسة من ملف PDF",
                run_label: "حجب PDF",
            },
        ),
        (
            "T-CMP-13",
            ToolText {
                name: "إصلاح PDF",
                one_line: "استعد ملف PDF تالفاً ليُفتح مجدداً.",
                task_sentence: "أصلح ملف PDF تالفاً",
                run_label: "إصلاح PDF",
            },
        ),
        (
            "T-VEW-02",
            ToolText {
                name: "مقارنة ملفات PDF",
                one_line: "اعرض ما تغيّر بين نسختين من ملف PDF.",
                task_sentence: "قارن بين ملفي PDF",
                run_label: "مقارنة ملفات PDF",
            },
        ),
        (
            "T-C2P-35",
            ToolText {
                name: "مسح ضوئي إلى PDF",
                one_line: "حوّل الصفحات الممسوحة والصور إلى PDF.",
                task_sentence: "امسح الصفحات إلى PDF",
                run_label: "تحويل إلى PDF",
            },
        ),
        (
            "T-ORG-07",
            ToolText {
                name: "إضافة صفحة فارغة",
                one_line: "أضف صفحة فارغة في النهاية بنفس حجم الصفحة الأخيرة.",
                task_sentence: "أضف صفحة فارغة إلى PDF",
                run_label: "إضافة صفحة فارغة",
            },
        ),
        (
            "T-ORG-08",
            ToolText {
                name: "عكس الصفحات",
                one_line: "اعكس ترتيب جميع صفحات ملف PDF.",
                task_sentence: "اعكس صفحات ملف PDF",
                run_label: "عكس الصفحات",
            },
        ),
        (
            "T-ORG-11",
            ToolText {
                name: "التناوب والدمج",
                one_line: "انسج صفحات ملفين أو أكثر من PDF بالتناوب.",
                task_sentence: "ادمج صفحات PDF بالتناوب",
                run_label: "التناوب والدمج",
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
        // M23: target-size variants (T-CMP-02..06); M24 adds T-CMP-07.
        (
            "T-CMP-02",
            ToolText {
                name: "Auf 100 KB komprimieren",
                one_line: "Verkleinern Sie eine PDF-Datei auf etwa 100 KB.",
                task_sentence: "PDF-Datei auf etwa 100 KB verkleinern",
                run_label: "Auf 100 KB komprimieren",
            },
        ),
        (
            "T-CMP-03",
            ToolText {
                name: "Auf 200 KB komprimieren",
                one_line: "Verkleinern Sie eine PDF-Datei auf etwa 200 KB.",
                task_sentence: "PDF-Datei auf etwa 200 KB verkleinern",
                run_label: "Auf 200 KB komprimieren",
            },
        ),
        (
            "T-CMP-04",
            ToolText {
                name: "Auf 500 KB komprimieren",
                one_line: "Verkleinern Sie eine PDF-Datei auf etwa 500 KB.",
                task_sentence: "PDF-Datei auf etwa 500 KB verkleinern",
                run_label: "Auf 500 KB komprimieren",
            },
        ),
        (
            "T-CMP-05",
            ToolText {
                name: "Auf 1 MB komprimieren",
                one_line: "Verkleinern Sie eine PDF-Datei auf etwa 1 MB.",
                task_sentence: "PDF-Datei auf etwa 1 MB verkleinern",
                run_label: "Auf 1 MB komprimieren",
            },
        ),
        (
            "T-CMP-06",
            ToolText {
                name: "Auf 2 MB komprimieren",
                one_line: "Verkleinern Sie eine PDF-Datei auf etwa 2 MB.",
                task_sentence: "PDF-Datei auf etwa 2 MB verkleinern",
                run_label: "Auf 2 MB komprimieren",
            },
        ),
        // M24: T-CMP-07 Compress for Email (target 10 MB, U-1 resolved).
        (
            "T-CMP-07",
            ToolText {
                name: "Für E-Mail komprimieren",
                one_line: "Verkleinern Sie eine PDF-Datei auf etwa 10 MB, damit sie als E-Mail-Anhang passt.",
                task_sentence: "PDF-Datei so verkleinern, dass sie als E-Mail-Anhang passt",
                run_label: "Für E-Mail komprimieren",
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
                run_label: "PDF bearbeiten",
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
            "T-SEC-08",
            ToolText {
                name: "Digitale Signatur",
                one_line: "Signieren Sie eine PDF-Datei mit Ihrem eigenen X.509-Zertifikat, damit jeder prüfen kann, wer sie signiert hat und ob sie sich seitdem geändert hat.",
                task_sentence: "PDF-Datei mit einem Zertifikat signieren",
                run_label: "Mit Zertifikat signieren",
            },
        ),
        (
            "T-SEC-09",
            ToolText {
                name: "Signatur prüfen",
                one_line: "Prüfen Sie die digitalen Signaturen einer PDF-Datei: wer sie signiert hat, ob sie sich seitdem geändert hat und ob das Zertifikat damals gültig war.",
                task_sentence: "Digitale Signaturen einer PDF-Datei prüfen",
                run_label: "Signatur prüfen",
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
        (
            "T-EDT-04",
            ToolText {
                name: "Wasserzeichen",
                one_line: "Stempeln Sie Text oder ein Bild auf die Seiten einer PDF-Datei.",
                task_sentence: "Wasserzeichen zu einer PDF-Datei hinzufügen",
                run_label: "Wasserzeichen hinzufügen",
            },
        ),
        (
            "T-ORG-25",
            ToolText {
                name: "Seitenzahlen",
                one_line: "Stempeln Sie Seitenzahlen auf die Seiten einer PDF-Datei.",
                task_sentence: "Seitenzahlen zu einer PDF-Datei hinzufügen",
                run_label: "Seitenzahlen hinzufügen",
            },
        ),
        (
            "T-ORG-06",
            ToolText {
                name: "Seiten löschen",
                one_line: "Entfernen Sie ausgewählte Seiten aus einer PDF-Datei und behalten Sie den Rest.",
                task_sentence: "Seiten aus einer PDF-Datei löschen",
                run_label: "Seiten löschen",
            },
        ),
        (
            "T-ORG-05",
            ToolText {
                name: "Seiten extrahieren",
                one_line: "Speichern Sie ausgewählte Seiten einer PDF-Datei als neue Dateien.",
                task_sentence: "Seiten aus einer PDF-Datei extrahieren",
                run_label: "Seiten extrahieren",
            },
        ),
        (
            "T-EDT-03",
            ToolText {
                name: "PDF zuschneiden",
                one_line: "Schneiden Sie die Ränder der Seiten einer PDF-Datei zu.",
                task_sentence: "Ränder einer PDF-Datei zuschneiden",
                run_label: "PDF zuschneiden",
            },
        ),
        (
            "T-EDT-06",
            ToolText {
                name: "Kopf- und Fußzeile",
                one_line: "Fügen Sie den Seiten einer PDF-Datei wiederholten Kopf- und Fußzeilentext hinzu.",
                task_sentence: "Kopf- und Fußzeile zu einer PDF-Datei hinzufügen",
                run_label: "Kopf- & Fußzeile hinzufügen",
            },
        ),
        (
            "T-CFP-08",
            ToolText {
                name: "PDF zu Excel",
                one_line: "Wandeln Sie eine PDF-Datei in eine Excel-Tabelle um.",
                task_sentence: "PDF-Datei in Excel umwandeln",
                run_label: "In Excel umwandeln",
            },
        ),
        (
            "T-CFP-16",
            ToolText {
                name: "PDF zu PowerPoint",
                one_line: "Wandeln Sie eine PDF-Datei in eine bearbeitbare PowerPoint-Präsentation um.",
                task_sentence: "PDF-Datei in PowerPoint umwandeln",
                run_label: "In PowerPoint umwandeln",
            },
        ),
        (
            "T-C2P-02",
            ToolText {
                name: "Excel zu PDF",
                one_line: "Wandeln Sie eine Excel-Tabelle in eine PDF-Datei um.",
                task_sentence: "Excel in PDF umwandeln",
                run_label: "In PDF umwandeln",
            },
        ),
        (
            "T-C2P-03",
            ToolText {
                name: "PowerPoint zu PDF",
                one_line: "Wandeln Sie eine PowerPoint-Präsentation in eine PDF-Datei um.",
                task_sentence: "PowerPoint in PDF umwandeln",
                run_label: "In PDF umwandeln",
            },
        ),
        (
            "T-CMP-08",
            ToolText {
                name: "PDF zu PDF/A",
                one_line: "Speichern Sie eine PDF-Datei als PDF/A-Archivdatei.",
                task_sentence: "PDF-Datei als PDF/A speichern",
                run_label: "In PDF/A umwandeln",
            },
        ),
        (
            "T-C2P-34",
            ToolText {
                name: "HTML zu PDF",
                one_line: "Wandeln Sie eine Webseite oder HTML-Datei in eine PDF-Datei um.",
                task_sentence: "HTML in PDF umwandeln",
                run_label: "In PDF umwandeln",
            },
        ),
        (
            "T-SEC-11",
            ToolText {
                name: "PDF schwärzen",
                one_line: "Schwärzen Sie vertrauliche Texte und Bilder — endgültig entfernt, nicht nur abgedeckt.",
                task_sentence: "Vertrauliche Teile einer PDF-Datei schwärzen",
                run_label: "PDF schwärzen",
            },
        ),
        (
            "T-CMP-13",
            ToolText {
                name: "PDF reparieren",
                one_line: "Stellen Sie eine beschädigte PDF-Datei wieder her, damit sie sich wieder öffnen lässt.",
                task_sentence: "Beschädigte PDF-Datei reparieren",
                run_label: "PDF reparieren",
            },
        ),
        (
            "T-VEW-02",
            ToolText {
                name: "PDFs vergleichen",
                one_line: "Zeigen Sie, was sich zwischen zwei Versionen einer PDF-Datei geändert hat.",
                task_sentence: "Zwei PDF-Dateien vergleichen",
                run_label: "PDFs vergleichen",
            },
        ),
        (
            "T-C2P-35",
            ToolText {
                name: "Scan zu PDF",
                one_line: "Wandeln Sie gescannte Seiten und Fotos in eine PDF-Datei um.",
                task_sentence: "Seiten in eine PDF-Datei scannen",
                run_label: "In PDF umwandeln",
            },
        ),
        (
            "T-ORG-07",
            ToolText {
                name: "Leere Seite hinzufügen",
                one_line: "Füge am Ende eine leere Seite in der Größe der letzten Seite hinzu.",
                task_sentence: "Füge eine leere Seite zu einem PDF hinzu",
                run_label: "Leere Seite hinzufügen",
            },
        ),
        (
            "T-ORG-08",
            ToolText {
                name: "Seiten umkehren",
                one_line: "Kehre die Reihenfolge aller Seiten eines PDFs um.",
                task_sentence: "Kehre die Seiten eines PDFs um",
                run_label: "Seiten umkehren",
            },
        ),
        (
            "T-ORG-11",
            ToolText {
                name: "Abwechseln & Mischen",
                one_line: "Verwebe Seiten aus zwei oder mehr PDFs abwechselnd.",
                task_sentence: "Mische PDF-Seiten abwechselnd",
                run_label: "Abwechseln & Mischen",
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

/// Filter labels for the native file picker with the first filter
/// matching the tool's accepted extensions (M12 fix): PDF tools get
/// "PDF files", image tools "Image files", Word tools "Word
/// documents", anything else "Supported files"; the second filter is
/// always "All files". All four primary labels are translated in
/// every language (M11f rule: translate everything).
pub fn dialog_filter_labels_for(
    lang: Language,
    extensions: &[&str],
) -> (&'static str, &'static str) {
    const IMAGE_EXTS: [&str; 8] = ["jpg", "jpeg", "png", "webp", "bmp", "tiff", "heic", "gif"];
    let (_, all) = dialog_filter_labels(lang);
    if extensions.len() == 1 && extensions[0] == "pdf" {
        dialog_filter_labels(lang)
    } else if !extensions.is_empty() && extensions.iter().all(|e| IMAGE_EXTS.contains(e)) {
        match lang {
            Language::English => ("Image files", all),
            Language::Arabic => ("ملفات الصور", all),
            Language::German => ("Bilddateien", all),
        }
    } else if extensions.len() == 2 && extensions.contains(&"docx") && extensions.contains(&"doc") {
        match lang {
            Language::English => ("Word documents", all),
            Language::Arabic => ("مستندات Word", all),
            Language::German => ("Word-Dokumente", all),
        }
    } else if extensions.len() == 2 && extensions.contains(&"xlsx") && extensions.contains(&"xls") {
        // M20: Excel to PDF.
        match lang {
            Language::English => ("Spreadsheets", all),
            Language::Arabic => ("جداول البيانات", all),
            Language::German => ("Tabellen", all),
        }
    } else if extensions.len() == 2 && extensions.contains(&"pptx") && extensions.contains(&"ppt") {
        // M20: PowerPoint to PDF.
        match lang {
            Language::English => ("Presentations", all),
            Language::Arabic => ("العروض التقديمية", all),
            Language::German => ("Präsentationen", all),
        }
    } else if extensions.len() == 2 && extensions.contains(&"html") && extensions.contains(&"htm") {
        // M20: HTML to PDF.
        match lang {
            Language::English => ("HTML files", all),
            Language::Arabic => ("ملفات HTML", all),
            Language::German => ("HTML-Dateien", all),
        }
    } else {
        match lang {
            Language::English => ("Supported files", all),
            Language::Arabic => ("الملفات المدعومة", all),
            Language::German => ("Unterstützte Dateien", all),
        }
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
    /// M22 — `PDF to SVG needs one input file.`
    pub svg_needs_one: &'static str,
    /// M22 — `PDF to SVG needs exactly one input file.`
    pub svg_needs_exactly_one: &'static str,
    /// M22 — `Digital Signature needs one input file.`
    pub digisign_needs_one: &'static str,
    /// M22 — `Digital Signature needs exactly one input file.`
    pub digisign_needs_exactly_one: &'static str,
    /// M22 — `Choose a certificate file first.`
    pub digisign_needs_cert: &'static str,
    /// M22 — `Validate Signature needs one input file.`
    pub validate_needs_one: &'static str,
    /// M22 — `Validate Signature needs exactly one input file.`
    pub validate_needs_exactly_one: &'static str,
    /// M22 note — `Converted {} pages to SVG ({} warnings).`
    pub svg_note: &'static str,
    /// M22 note — `Digitally signed by {}.`
    pub digisign_note: &'static str,
    /// M22 note — `Checked {} signature(s): {}.`
    pub validate_note: &'static str,
    /// M22 note — `Removed metadata: {}.`
    pub redact_metadata_note: &'static str,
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
    /// M19 — `Watermark needs one input file.`
    pub watermark_needs_one: &'static str,
    /// M19 — `Watermark needs exactly one input file.`
    pub watermark_needs_exactly_one: &'static str,
    /// M19 — `Page Numbers needs one input file.`
    pub pagenumbers_needs_one: &'static str,
    /// M19 — `Page Numbers needs exactly one input file.`
    pub pagenumbers_needs_exactly_one: &'static str,
    /// M19 — `Delete Pages needs one input file.`
    pub delete_needs_one: &'static str,
    /// M19 — `Delete Pages needs exactly one input file.`
    pub delete_needs_exactly_one: &'static str,
    /// M19 — `Extract Pages needs one input file.`
    pub extract_needs_one: &'static str,
    /// M19 — `Extract Pages needs exactly one input file.`
    pub extract_needs_exactly_one: &'static str,
    /// M19 — `Crop needs one input file.`
    pub crop_needs_one: &'static str,
    /// M19 — `Crop needs exactly one input file.`
    pub crop_needs_exactly_one: &'static str,
    /// M19 — `Header & Footer needs one input file.`
    pub headerfooter_needs_one: &'static str,
    /// M19 — `Header & Footer needs exactly one input file.`
    pub headerfooter_needs_exactly_one: &'static str,
    /// M26 — `The blank pages cannot be inserted there: choose a page from 1 to {}.` (`{}` = page count)
    pub blank_bad_position: &'static str,
    /// M26 — `The number of blank pages must be a whole number from 1 to 1000.`
    pub blank_bad_count: &'static str,
    /// M26 — `The number of pages per turn must be a whole number from 1 to 10000.`
    pub mix_bad_step: &'static str,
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
    /// Note: `The output is password-protected ({}). Not allowed: {}.`
    /// (`{}` = strength name, `{}` = denied actions, localised)
    pub protect_note_denied: &'static str,
    /// `No embedded images were found in this PDF.`
    pub extract_no_images: &'static str,
    /// Note: `{} embedded image(s) could not be extracted.`
    pub extract_skipped: &'static str,
    /// Note: `The output is no longer password-protected.`
    pub unlock_note: &'static str,
    /// M20 — `PDF to Word needs one input file.`
    pub pdf_to_word_needs_one: &'static str,
    /// M20 — `PDF to Word needs exactly one input file.`
    pub pdf_to_word_needs_exactly_one: &'static str,
    /// M20 — `PDF to Excel needs one input file.`
    pub pdf_to_excel_needs_one: &'static str,
    /// M20 — `PDF to Excel needs exactly one input file.`
    pub pdf_to_excel_needs_exactly_one: &'static str,
    /// M20 — `PDF to PowerPoint needs one input file.`
    pub pdf_to_powerpoint_needs_one: &'static str,
    /// M20 — `PDF to PowerPoint needs exactly one input file.`
    pub pdf_to_powerpoint_needs_exactly_one: &'static str,
    /// M20 — `Word to PDF needs one input file.`
    pub word_to_pdf_needs_one: &'static str,
    /// M20 — `Word to PDF needs exactly one input file.`
    pub word_to_pdf_needs_exactly_one: &'static str,
    /// M20 — `Excel to PDF needs one input file.`
    pub excel_to_pdf_needs_one: &'static str,
    /// M20 — `Excel to PDF needs exactly one input file.`
    pub excel_to_pdf_needs_exactly_one: &'static str,
    /// M20 — `PowerPoint to PDF needs one input file.`
    pub powerpoint_to_pdf_needs_one: &'static str,
    /// M20 — `PowerPoint to PDF needs exactly one input file.`
    pub powerpoint_to_pdf_needs_exactly_one: &'static str,
    /// M20 — `PDF to PDF/A needs one input file.`
    pub pdfa_needs_one: &'static str,
    /// M20 — `PDF to PDF/A needs exactly one input file.`
    pub pdfa_needs_exactly_one: &'static str,
    /// M20 — `HTML to PDF needs one input file.`
    pub html_to_pdf_needs_one: &'static str,
    /// M20 — `HTML to PDF needs exactly one input file.`
    pub html_to_pdf_needs_exactly_one: &'static str,
    /// M20 — `The download failed: {}`
    /// (`{}` = engine reason, untranslated)
    pub download_failed: &'static str,
    /// M20 — Note: `Saved as {}.`
    /// (`{}` = PDF/A level label, e.g. `PDF/A-2b`)
    pub pdfa_note: &'static str,
    /// M20 — Note: `Converted with LibreOffice {}.`
    /// (`{}` = engine version)
    pub office_note: &'static str,
    /// M21 — `Redact needs one PDF file.`
    pub redact_needs_one: &'static str,
    /// M21 — `Redact takes exactly one PDF file.`
    pub redact_needs_exactly_one: &'static str,
    /// M21 — `Compare needs exactly two PDF files — the old version and the new version.`
    pub compare_needs_two: &'static str,
    /// M21 — `Repair needs one PDF file.`
    pub repair_needs_one: &'static str,
    /// M21 — `Repair takes exactly one PDF file.`
    pub repair_needs_exactly_one: &'static str,
    /// M21 — `Edit needs one PDF file.`
    pub edit_needs_one: &'static str,
    /// M21 — `Edit takes exactly one PDF file.`
    pub edit_needs_exactly_one: &'static str,
    /// M21 — `Sign needs one PDF file.`
    pub sign_needs_one: &'static str,
    /// M21 — `Sign takes exactly one PDF file.`
    pub sign_needs_exactly_one: &'static str,
    /// M21 — `Scan to PDF needs at least one image file.`
    pub scan_needs_one: &'static str,
    /// M21 — `Redacted {} matches on {} pages; {} text strings scrubbed from the file.`
    pub redact_note: &'static str,
    /// M21 — `{} matches were painted over, but their text could not be matched to a content string.`
    pub redact_painted_only_note: &'static str,
    /// M21 — `{} of {} page pairs differ; the report lists every change.`
    pub compare_note: &'static str,
    /// M21 — `Recovered {} of {} pages; lost pages: {}.`
    pub repair_note: &'static str,
    /// M21 — `Added {} items; filled {} form fields.`
    pub edit_note: &'static str,
    /// M21 — `Signature placed; {} fields placed.`
    pub sign_note: &'static str,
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
    svg_needs_one: "PDF to SVG needs one input file.",
    svg_needs_exactly_one: "PDF to SVG needs exactly one input file.",
    digisign_needs_one: "Digital Signature needs one input file.",
    digisign_needs_exactly_one: "Digital Signature needs exactly one input file.",
    digisign_needs_cert: "Choose a certificate file first.",
    validate_needs_one: "Validate Signature needs one input file.",
    validate_needs_exactly_one: "Validate Signature needs exactly one input file.",
    svg_note: "Converted {} pages to SVG ({} warnings).",
    digisign_note: "Digitally signed by {}.",
    validate_note: "Checked {} signature(s): {}.",
    redact_metadata_note: "Removed metadata: {}.",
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
    watermark_needs_one: "Watermark needs one input file.",
    watermark_needs_exactly_one: "Watermark needs exactly one input file.",
    pagenumbers_needs_one: "Page Numbers needs one input file.",
    pagenumbers_needs_exactly_one: "Page Numbers needs exactly one input file.",
    delete_needs_one: "Delete Pages needs one input file.",
    delete_needs_exactly_one: "Delete Pages needs exactly one input file.",
    extract_needs_one: "Extract Pages needs one input file.",
    extract_needs_exactly_one: "Extract Pages needs exactly one input file.",
    crop_needs_one: "Crop needs one input file.",
    crop_needs_exactly_one: "Crop needs exactly one input file.",
    headerfooter_needs_one: "Header & Footer needs one input file.",
    headerfooter_needs_exactly_one: "Header & Footer needs exactly one input file.",
    blank_bad_position: "The blank pages cannot be inserted there: choose a page from 1 to {}.",
    blank_bad_count: "The number of blank pages must be a whole number from 1 to 1000.",
    mix_bad_step: "The number of pages per turn must be a whole number from 1 to 10000.",
    image_convert_failed: "{} could not be converted ({}).",
    compress_note: "Compressed from {} bytes to {} bytes ({}% smaller).",
    ocr_none_needed: "No page needed recognition — every page already has text.",
    protect_note: "The output is password-protected ({}).",
    protect_note_denied: "The output is password-protected ({}). Not allowed: {}.",
    extract_no_images: "No embedded images were found in this PDF.",
    extract_skipped: "{} embedded image(s) could not be extracted.",
    unlock_note: "The output is no longer password-protected.",
    pdf_to_word_needs_one: "PDF to Word needs one input file.",
    pdf_to_word_needs_exactly_one: "PDF to Word needs exactly one input file.",
    pdf_to_excel_needs_one: "PDF to Excel needs one input file.",
    pdf_to_excel_needs_exactly_one: "PDF to Excel needs exactly one input file.",
    pdf_to_powerpoint_needs_one: "PDF to PowerPoint needs one input file.",
    pdf_to_powerpoint_needs_exactly_one: "PDF to PowerPoint needs exactly one input file.",
    word_to_pdf_needs_one: "Word to PDF needs one input file.",
    word_to_pdf_needs_exactly_one: "Word to PDF needs exactly one input file.",
    excel_to_pdf_needs_one: "Excel to PDF needs one input file.",
    excel_to_pdf_needs_exactly_one: "Excel to PDF needs exactly one input file.",
    powerpoint_to_pdf_needs_one: "PowerPoint to PDF needs one input file.",
    powerpoint_to_pdf_needs_exactly_one: "PowerPoint to PDF needs exactly one input file.",
    pdfa_needs_one: "PDF to PDF/A needs one input file.",
    pdfa_needs_exactly_one: "PDF to PDF/A needs exactly one input file.",
    html_to_pdf_needs_one: "HTML to PDF needs one input file.",
    html_to_pdf_needs_exactly_one: "HTML to PDF needs exactly one input file.",
    download_failed: "The download failed: {}",
    pdfa_note: "Saved as {}.",
    office_note: "Converted with LibreOffice {}.",
    redact_needs_one: "Redact needs one PDF file.",
    redact_needs_exactly_one: "Redact takes exactly one PDF file.",
    compare_needs_two: "Compare needs exactly two PDF files — the old version and the new version.",
    repair_needs_one: "Repair needs one PDF file.",
    repair_needs_exactly_one: "Repair takes exactly one PDF file.",
    edit_needs_one: "Edit needs one PDF file.",
    edit_needs_exactly_one: "Edit takes exactly one PDF file.",
    sign_needs_one: "Sign needs one PDF file.",
    sign_needs_exactly_one: "Sign takes exactly one PDF file.",
    scan_needs_one: "Scan to PDF needs at least one image file.",
    redact_note: "Redacted {} matches on {} pages; {} text strings scrubbed from the file.",
    redact_painted_only_note: "{} matches were painted over, but their text could not be matched to a content string.",
    compare_note: "{} of {} page pairs differ; the report lists every change.",
    repair_note: "Recovered {} of {} pages; lost pages: {}.",
    edit_note: "Added {} items; filled {} form fields.",
    sign_note: "Signature placed; {} fields placed.",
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
    svg_needs_one: "تحويل PDF إلى SVG يحتاج إلى ملف إدخال واحد.",
    svg_needs_exactly_one: "تحويل PDF إلى SVG يحتاج إلى ملف إدخال واحد بالضبط.",
    digisign_needs_one: "التوقيع الرقمي يحتاج إلى ملف إدخال واحد.",
    digisign_needs_exactly_one: "التوقيع الرقمي يحتاج إلى ملف إدخال واحد بالضبط.",
    digisign_needs_cert: "اختر ملف شهادة أولاً.",
    validate_needs_one: "التحقق من التوقيع يحتاج إلى ملف إدخال واحد.",
    validate_needs_exactly_one: "التحقق من التوقيع يحتاج إلى ملف إدخال واحد بالضبط.",
    svg_note: "تم التحويل إلى SVG لـ {} صفحات ({} تحذيرات).",
    digisign_note: "تم التوقيع رقمياً بواسطة {}.",
    validate_note: "تم فحص {} توقيع(ات): {}.",
    redact_metadata_note: "تمت إزالة البيانات الوصفية: {}.",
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
    watermark_needs_one: "العلامة المائية تحتاج إلى ملف إدخال واحد.",
    watermark_needs_exactly_one: "العلامة المائية تحتاج إلى ملف إدخال واحد بالضبط.",
    pagenumbers_needs_one: "ترقيم الصفحات يحتاج إلى ملف إدخال واحد.",
    pagenumbers_needs_exactly_one: "ترقيم الصفحات يحتاج إلى ملف إدخال واحد بالضبط.",
    delete_needs_one: "حذف الصفحات يحتاج إلى ملف إدخال واحد.",
    delete_needs_exactly_one: "حذف الصفحات يحتاج إلى ملف إدخال واحد بالضبط.",
    extract_needs_one: "استخراج الصفحات يحتاج إلى ملف إدخال واحد.",
    extract_needs_exactly_one: "استخراج الصفحات يحتاج إلى ملف إدخال واحد بالضبط.",
    crop_needs_one: "القص يحتاج إلى ملف إدخال واحد.",
    crop_needs_exactly_one: "القص يحتاج إلى ملف إدخال واحد بالضبط.",
    headerfooter_needs_one: "الترويسة والتذييل تحتاج إلى ملف إدخال واحد.",
    headerfooter_needs_exactly_one: "الترويسة والتذييل تحتاج إلى ملف إدخال واحد بالضبط.",
    blank_bad_position: "لا يمكن إدراج الصفحات الفارغة هناك: اختر صفحة من 1 إلى {}.",
    blank_bad_count: "يجب أن يكون عدد الصفحات الفارغة عددًا صحيحًا من 1 إلى 1000.",
    mix_bad_step: "يجب أن يكون عدد الصفحات في كل دور عددًا صحيحًا من 1 إلى 10000.",
    image_convert_failed: "تعذّر تحويل \"{}\" ({}).",
    compress_note: "تم الضغط من {} بايت إلى {} بايت (أصغر بنسبة {}٪).",
    ocr_none_needed: "لا صفحة تحتاج إلى تعرف — كل صفحة تحتوي على نص بالفعل.",
    protect_note: "الإخراج محمي بكلمة مرور ({}).",
    protect_note_denied: "الإخراج محمي بكلمة مرور ({}). غير مسموح به: {}.",
    extract_no_images: "لم يتم العثور على صور مضمّنة في ملف PDF هذا.",
    extract_skipped: "تعذّر استخراج {} صورة (صور) مضمّنة.",
    unlock_note: "الإخراج لم يعد محمياً بكلمة مرور.",
    pdf_to_word_needs_one: "تحويل PDF إلى Word يحتاج إلى ملف إدخال واحد.",
    pdf_to_word_needs_exactly_one: "تحويل PDF إلى Word يحتاج إلى ملف إدخال واحد بالضبط.",
    pdf_to_excel_needs_one: "تحويل PDF إلى Excel يحتاج إلى ملف إدخال واحد.",
    pdf_to_excel_needs_exactly_one: "تحويل PDF إلى Excel يحتاج إلى ملف إدخال واحد بالضبط.",
    pdf_to_powerpoint_needs_one: "تحويل PDF إلى PowerPoint يحتاج إلى ملف إدخال واحد.",
    pdf_to_powerpoint_needs_exactly_one: "تحويل PDF إلى PowerPoint يحتاج إلى ملف إدخال واحد بالضبط.",
    word_to_pdf_needs_one: "تحويل Word إلى PDF يحتاج إلى ملف إدخال واحد.",
    word_to_pdf_needs_exactly_one: "تحويل Word إلى PDF يحتاج إلى ملف إدخال واحد بالضبط.",
    excel_to_pdf_needs_one: "تحويل Excel إلى PDF يحتاج إلى ملف إدخال واحد.",
    excel_to_pdf_needs_exactly_one: "تحويل Excel إلى PDF يحتاج إلى ملف إدخال واحد بالضبط.",
    powerpoint_to_pdf_needs_one: "تحويل PowerPoint إلى PDF يحتاج إلى ملف إدخال واحد.",
    powerpoint_to_pdf_needs_exactly_one: "تحويل PowerPoint إلى PDF يحتاج إلى ملف إدخال واحد بالضبط.",
    pdfa_needs_one: "تحويل PDF إلى PDF/A يحتاج إلى ملف إدخال واحد.",
    pdfa_needs_exactly_one: "تحويل PDF إلى PDF/A يحتاج إلى ملف إدخال واحد بالضبط.",
    html_to_pdf_needs_one: "تحويل HTML إلى PDF يحتاج إلى ملف إدخال واحد.",
    html_to_pdf_needs_exactly_one: "تحويل HTML إلى PDF يحتاج إلى ملف إدخال واحد بالضبط.",
    download_failed: "فشل التنزيل: {}",
    pdfa_note: "تم الحفظ بتنسيق {}.",
    office_note: "تم التحويل باستخدام LibreOffice {}.",
    redact_needs_one: "يتطلب الحجب ملف PDF واحداً.",
    redact_needs_exactly_one: "الحجب يقبل ملف PDF واحداً فقط.",
    compare_needs_two: "تتطلب المقارنة ملفي PDF بالضبط — النسخة القديمة والنسخة الجديدة.",
    repair_needs_one: "يتطلب الإصلاح ملف PDF واحداً.",
    repair_needs_exactly_one: "الإصلاح يقبل ملف PDF واحداً فقط.",
    edit_needs_one: "يتطلب التحرير ملف PDF واحداً.",
    edit_needs_exactly_one: "التحرير يقبل ملف PDF واحداً فقط.",
    sign_needs_one: "يتطلب التوقيع ملف PDF واحداً.",
    sign_needs_exactly_one: "التوقيع يقبل ملف PDF واحداً فقط.",
    scan_needs_one: "يتطلب المسح الضوئي إلى PDF ملف صورة واحداً على الأقل.",
    redact_note: "تم حجب {} نتيجة في {} صفحات؛ وأُزيلت {} سلسلة نصية من الملف.",
    redact_painted_only_note: "تمت تغطية {} نتيجة بالطلاء، لكن تعذّرت مطابقة نصها مع سلسلة محتوى.",
    compare_note: "تختلف {} من {} أزواج صفحات؛ والتقرير يسرد كل تغيير.",
    repair_note: "تمت استعادة {} من {} صفحات؛ الصفحات المفقودة: {}.",
    edit_note: "تمت إضافة {} عنصر؛ وتمت تعبئة {} حقل نموذج.",
    sign_note: "تم وضع التوقيع؛ وتم وضع {} حقل.",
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
    svg_needs_one: "PDF in SVG umwandeln braucht eine Eingabedatei.",
    svg_needs_exactly_one: "PDF in SVG umwandeln braucht genau eine Eingabedatei.",
    digisign_needs_one: "Digitale Signatur braucht eine Eingabedatei.",
    digisign_needs_exactly_one: "Digitale Signatur braucht genau eine Eingabedatei.",
    digisign_needs_cert: "Wählen Sie zuerst eine Zertifikatdatei.",
    validate_needs_one: "Signatur prüfen braucht eine Eingabedatei.",
    validate_needs_exactly_one: "Signatur prüfen braucht genau eine Eingabedatei.",
    svg_note: "{} Seiten in SVG umgewandelt ({} Warnungen).",
    digisign_note: "Digital signiert von {}.",
    validate_note: "{} Signatur(en) geprüft: {}.",
    redact_metadata_note: "Metadaten entfernt: {}.",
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
    watermark_needs_one: "Das Wasserzeichen benötigt eine Eingabedatei.",
    watermark_needs_exactly_one: "Das Wasserzeichen benötigt genau eine Eingabedatei.",
    pagenumbers_needs_one: "Seitenzahlen benötigen eine Eingabedatei.",
    pagenumbers_needs_exactly_one: "Seitenzahlen benötigen genau eine Eingabedatei.",
    delete_needs_one: "Seiten löschen benötigt eine Eingabedatei.",
    delete_needs_exactly_one: "Seiten löschen benötigt genau eine Eingabedatei.",
    extract_needs_one: "Seiten extrahieren benötigt eine Eingabedatei.",
    extract_needs_exactly_one: "Seiten extrahieren benötigt genau eine Eingabedatei.",
    crop_needs_one: "Zuschneiden benötigt eine Eingabedatei.",
    crop_needs_exactly_one: "Zuschneiden benötigt genau eine Eingabedatei.",
    headerfooter_needs_one: "Kopf- und Fußzeile benötigt eine Eingabedatei.",
    headerfooter_needs_exactly_one: "Kopf- und Fußzeile benötigt genau eine Eingabedatei.",
    blank_bad_position: "Die leeren Seiten können dort nicht eingefügt werden: Wählen Sie eine Seite von 1 bis {}.",
    blank_bad_count: "Die Anzahl der leeren Seiten muss eine ganze Zahl von 1 bis 1000 sein.",
    mix_bad_step: "Die Seitenzahl pro Durchgang muss eine ganze Zahl von 1 bis 10000 sein.",
    image_convert_failed: "\"{}\" konnte nicht umgewandelt werden ({}).",
    compress_note: "Von {} Byte auf {} Byte komprimiert ({} % kleiner).",
    ocr_none_needed: "Keine Seite musste erkannt werden — jede Seite enthält bereits Text.",
    protect_note: "Die Ausgabe ist passwortgeschützt ({}).",
    protect_note_denied: "Die Ausgabe ist passwortgeschützt ({}). Nicht erlaubt: {}.",
    extract_no_images: "In dieser PDF-Datei wurden keine eingebetteten Bilder gefunden.",
    extract_skipped: "{} eingebettete(s) Bild(er) konnte(n) nicht extrahiert werden.",
    unlock_note: "Die Ausgabe ist nicht mehr passwortgeschützt.",
    pdf_to_word_needs_one: "PDF zu Word benötigt eine Eingabedatei.",
    pdf_to_word_needs_exactly_one: "PDF zu Word benötigt genau eine Eingabedatei.",
    pdf_to_excel_needs_one: "PDF zu Excel benötigt eine Eingabedatei.",
    pdf_to_excel_needs_exactly_one: "PDF zu Excel benötigt genau eine Eingabedatei.",
    pdf_to_powerpoint_needs_one: "PDF zu PowerPoint benötigt eine Eingabedatei.",
    pdf_to_powerpoint_needs_exactly_one: "PDF zu PowerPoint benötigt genau eine Eingabedatei.",
    word_to_pdf_needs_one: "Word zu PDF benötigt eine Eingabedatei.",
    word_to_pdf_needs_exactly_one: "Word zu PDF benötigt genau eine Eingabedatei.",
    excel_to_pdf_needs_one: "Excel zu PDF benötigt eine Eingabedatei.",
    excel_to_pdf_needs_exactly_one: "Excel zu PDF benötigt genau eine Eingabedatei.",
    powerpoint_to_pdf_needs_one: "PowerPoint zu PDF benötigt eine Eingabedatei.",
    powerpoint_to_pdf_needs_exactly_one: "PowerPoint zu PDF benötigt genau eine Eingabedatei.",
    pdfa_needs_one: "PDF zu PDF/A benötigt eine Eingabedatei.",
    pdfa_needs_exactly_one: "PDF zu PDF/A benötigt genau eine Eingabedatei.",
    html_to_pdf_needs_one: "HTML zu PDF benötigt eine Eingabedatei.",
    html_to_pdf_needs_exactly_one: "HTML zu PDF benötigt genau eine Eingabedatei.",
    download_failed: "Der Download ist fehlgeschlagen: {}",
    pdfa_note: "Gespeichert als {}.",
    office_note: "Konvertiert mit LibreOffice {}.",
    redact_needs_one: "Für das Schwärzen wird eine PDF-Datei benötigt.",
    redact_needs_exactly_one: "Schwärzen nimmt genau eine PDF-Datei.",
    compare_needs_two: "Vergleichen benötigt genau zwei PDF-Dateien — die alte und die neue Version.",
    repair_needs_one: "Für die Reparatur wird eine PDF-Datei benötigt.",
    repair_needs_exactly_one: "Die Reparatur nimmt genau eine PDF-Datei.",
    edit_needs_one: "Für das Bearbeiten wird eine PDF-Datei benötigt.",
    edit_needs_exactly_one: "Bearbeiten nimmt genau eine PDF-Datei.",
    sign_needs_one: "Für das Unterschreiben wird eine PDF-Datei benötigt.",
    sign_needs_exactly_one: "Unterschreiben nimmt genau eine PDF-Datei.",
    scan_needs_one: "Für Scan zu PDF wird mindestens eine Bilddatei benötigt.",
    redact_note: "{} Treffer auf {} Seiten geschwärzt; {} Textzeichenketten aus der Datei entfernt.",
    redact_painted_only_note: "{} Treffer wurden übermalt, ihr Text konnte jedoch keiner Textzeichenfolge zugeordnet werden.",
    compare_note: "{} von {} Seitenpaaren unterscheiden sich; der Bericht listet jede Änderung auf.",
    repair_note: "{} von {} Seiten wiederhergestellt; verlorene Seiten: {}.",
    edit_note: "{} Elemente hinzugefügt; {} Formularfelder ausgefüllt.",
    sign_note: "Unterschrift platziert; {} Felder platziert.",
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

/// M20 — the download-failed message, with the engine reason.
pub fn job_download_failed(lang: Language, detail: &str) -> String {
    fill(job_strings(lang).download_failed, &[detail])
}

/// M20 — PDF/A result note: the level actually produced.
pub fn job_pdfa_note(lang: Language, produced: &str) -> String {
    fill(job_strings(lang).pdfa_note, &[produced])
}

/// M20 — Office conversion result note: the engine version used.
pub fn job_office_note(lang: Language, version: &str) -> String {
    fill(job_strings(lang).office_note, &[version])
}

/// M21 — Redact result note: matches, pages touched, strings scrubbed.
pub fn job_redact_note(lang: Language, matches: usize, pages: usize, scrubbed: usize) -> String {
    fill(
        job_strings(lang).redact_note,
        &[&matches.to_string(), &pages.to_string(), &scrubbed.to_string()],
    )
}

/// M21 — Redact painted-only warning: matches whose text could not be
/// matched to a content string (painted over, not scrubbed).
pub fn job_redact_painted_only_note(lang: Language, n: usize) -> String {
    fill(job_strings(lang).redact_painted_only_note, &[&n.to_string()])
}

/// M21 — Compare result note: how many page pairs differ.
pub fn job_compare_note(lang: Language, different: usize, total: usize) -> String {
    fill(
        job_strings(lang).compare_note,
        &[&different.to_string(), &total.to_string()],
    )
}

/// M21 — Repair result note: pages recovered vs total, lost pages listed.
pub fn job_repair_note(lang: Language, recovered: usize, total: usize, lost: &str) -> String {
    fill(
        job_strings(lang).repair_note,
        &[&recovered.to_string(), &total.to_string(), lost],
    )
}

/// M21 — Edit result note: items added, form fields filled.
pub fn job_edit_note(lang: Language, items: usize, fields: usize) -> String {
    fill(
        job_strings(lang).edit_note,
        &[&items.to_string(), &fields.to_string()],
    )
}

/// M21 — Sign result note: fields placed alongside the signature.
pub fn job_sign_note(lang: Language, fields: usize) -> String {
    fill(job_strings(lang).sign_note, &[&fields.to_string()])
}

// M22 — SVG conversion note: pages written, warnings seen.
pub fn job_svg_note(lang: Language, pages: usize, warnings: usize) -> String {
    fill(
        job_strings(lang).svg_note,
        &[&pages.to_string(), &warnings.to_string()],
    )
}

/// M22 — Digital signature note: who signed.
pub fn job_digisign_note(lang: Language, signer: &str) -> String {
    fill(job_strings(lang).digisign_note, &[signer])
}

/// M22 — Validate Signature note: how many checks, summary line.
pub fn job_validate_note(lang: Language, n: usize, summary: &str) -> String {
    fill(job_strings(lang).validate_note, &[&n.to_string(), summary])
}

/// M22 — Redact metadata note: keys removed.
pub fn job_redact_metadata_note(lang: Language, keys: &str) -> String {
    fill(job_strings(lang).redact_metadata_note, &[keys])
}

/// Protect result note with the denied actions listed (M18): the
/// note names what the output forbids, so the panel states the
/// restrictions instead of only the strength. `denied` are the
/// localised short names from [`protect_restriction_name`].
pub fn job_protect_note_restricted(lang: Language, strength: &str, denied: &str) -> String {
    fill(job_strings(lang).protect_note_denied, &[strength, denied])
}

/// Extract result note: how many embedded images could not be
/// extracted (M18).
pub fn job_extract_skipped_note(lang: Language, n: usize) -> String {
    fill(
        job_strings(lang).extract_skipped,
        &[&n.to_string()],
    )
}

/// Localised short name of one denied Protect action (M18), for the
/// result note's denied list.
pub fn protect_restriction_name(
    lang: Language,
    kind: pdf_core::ProtectRestriction,
) -> &'static str {
    use pdf_core::ProtectRestriction::*;
    match (lang, kind) {
        (Language::English, Print) => "printing",
        (Language::English, Modify) => "modifying",
        (Language::English, Copy) => "copying",
        (Language::English, Annotate) => "comments",
        (Language::English, FillForms) => "filling in forms",
        (Language::English, AccessibilityExtract) => "accessibility extraction",
        (Language::English, Assemble) => "assembling",
        (Language::Arabic, Print) => "الطباعة",
        (Language::Arabic, Modify) => "التعديل",
        (Language::Arabic, Copy) => "النسخ",
        (Language::Arabic, Annotate) => "التعليقات",
        (Language::Arabic, FillForms) => "تعبئة النماذج",
        (Language::Arabic, AccessibilityExtract) => "استخراج النص لذوي الاحتياجات الخاصة",
        (Language::Arabic, Assemble) => "التجميع",
        (Language::German, Print) => "Drucken",
        (Language::German, Modify) => "Ändern",
        (Language::German, Copy) => "Kopieren",
        (Language::German, Annotate) => "Kommentare",
        (Language::German, FillForms) => "Ausfüllen von Formularen",
        (Language::German, AccessibilityExtract) => "Textextraktion für Barrierefreiheit",
        (Language::German, Assemble) => "Zusammenstellen",
    }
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
// App strings (M11f — final wiring)
//
// Every user-facing string `app.rs` still rendered from a hard-coded
// English literal, in one language. The English rows repeat the
// wording `app.rs` used before M11f verbatim (including the
// `pdf-core` Tesseract message, repeated from
// `pdf_core::TESSERACT_MISSING_MESSAGE`); the Arabic and German rows
// were composed fresh for this application (clean-room: nothing
// copied from any existing application's locale files).
//
// Reused, not duplicated here:
// * "Enter a password to protect this file." / "Enter the current
//   password to unlock this file." — already in `JobStrings`
//   (`job_strings(lang).enter_protect_password` /
//   `.enter_unlock_password`); `app.rs` reads them from there.
// * The "Recently used" heading — already in `RegistryStrings`
//   (`registry_strings(lang).heading_recently_used`).
// * Tool / category names and Run labels — `tool_display` /
//   `run_label` / `category_name` (M11f infrastructure worker).
//
// Deliberately identical in all three languages (technical codes,
// units and symbols with no words to translate — the same rule the
// M11f coverage report records for "AES-256" and file suffixes):
// * `method_text_vote` / `method_osd` / `method_osd_retry` — engine
//   detection-method codes, like the tool ids. The outcome words
//   (`method_osd_majority`, `method_unchanged`, `method_failed`) ARE
//   translated.
// * `rotate_180` ("180°"), `aes128` ("AES-128"), `dpi_suffix`
//   (" dpi") — number / standard name / unit abbreviation.
// * `percent_suffix` in German ("%"); Arabic uses "٪" (U+066A,
//   the Arabic percent sign — the same choice M11f made for the
//   Compress note).
//
// Plural-sensitive sentences are whole-sentence functions below
// (arch §6.3), not table fields: `done_notice`,
// `rotation_detail_note`, `only_n_files`, `status_tool`,
// `result_line`, `pages_hidden`, `recent_file_label`.
// ---------------------------------------------------------------------------

/// Every plain or `{}`-template string `app.rs` renders, in one
/// language. `{}` placeholders are filled by the helper functions
/// below via [`fill`]: a file name, a tool name, a count, a byte
/// size, or an engine detail — values that stay untranslated by
/// nature (file names, numbers, engine detail).
pub struct AppStrings {
    /// `A job is still running — cancel it before leaving this page.`
    pub job_still_running: &'static str,
    /// `"{}" is not built yet — it arrives with M9.` (`{}` = tool name)
    pub tool_not_built_m9: &'static str,
    /// `Done — {} files are ready below.` (`{}` = file count)
    pub done_files: &'static str,
    /// `Done — your file is ready below.`
    pub done_one: &'static str,
    /// `Cancelled — nothing was changed. Ready to run again.`
    pub cancelled_notice: &'static str,
    /// `Saved a copy as "{}".` (`{}` = file name)
    pub save_copy_as: &'static str,
    /// `Could not save a copy there.`
    pub save_copy_failed: &'static str,
    /// `"{}" cannot be used here — this tool accepts {}.`
    /// (`{}` = file name, `{}` = accepted extensions)
    pub cannot_use_here: &'static str,
    /// `Dropped PDFs were added to Merge. (The file-type sheet of
    /// ui-spec §7.3 is not built yet.)`
    pub dropped_pdfs_notice: &'static str,
    /// `Type what you want to do…  (Esc to close)`
    pub palette_hint: &'static str,
    /// `No tool matches "{}".` (`{}` = the typed query)
    pub no_tool_matches: &'static str,
    /// `Did you mean:`
    pub did_you_mean: &'static str,
    /// `Browse all tools`
    pub browse_all_tools: &'static str,
    /// `{} tools · Offline — files stay on this computer`
    /// (`{}` = tool count)
    pub status_home: &'static str,
    /// `Ready`
    pub ready: &'static str,
    /// `Recent Files`
    pub recent_files_heading: &'static str,
    /// `Could not open the file with its default app.`
    pub could_not_open_file: &'static str,
    /// `Could not open the folder.`
    pub could_not_open_folder: &'static str,
    /// `Auto-Rotate (detect each page)`
    pub rotate_auto: &'static str,
    /// `Manual turn`
    pub rotate_manual: &'static str,
    /// `90° clockwise`
    pub rotate_cw90: &'static str,
    /// `90° counter-clockwise`
    pub rotate_ccw90: &'static str,
    /// `180°`
    pub rotate_180: &'static str,
    /// `Resolution:`
    pub resolution_label: &'static str,
    /// ` dpi` (slider suffix — unit abbreviation)
    pub dpi_suffix: &'static str,
    /// `JPEG quality:`
    pub jpeg_quality_label: &'static str,
    /// `%` (slider suffix)
    pub percent_suffix: &'static str,
    /// `New password:`
    pub new_password: &'static str,
    /// `Confirm password:`
    pub confirm_password: &'static str,
    /// `The two passwords do not match.`
    pub passwords_do_not_match: &'static str,
    /// `Permissions password (optional):`
    pub permissions_password: &'static str,
    /// `Current password (if the file is already protected):`
    pub current_password_if_protected: &'static str,
    /// `AES-256 (recommended)`
    pub aes256_recommended: &'static str,
    /// `AES-128`
    pub aes128: &'static str,
    /// `Current password:`
    pub current_password: &'static str,
    /// `Tesseract is not installed, so OCR cannot run on this machine.`
    pub tesseract_not_installed: &'static str,
    /// `Document languages:`
    pub document_languages: &'static str,
    /// `Output`
    pub output_heading: &'static str,
    /// `Output folder:`
    pub output_folder_heading: &'static str,
    /// `Choose folder…`
    pub choose_folder: &'static str,
    /// `Try again`
    pub try_again: &'static str,
    /// `Rotation results:`
    pub rotation_results_heading: &'static str,
    /// `Page` (rotation table column)
    pub col_page: &'static str,
    /// `File` (rotation table column)
    pub col_file: &'static str,
    /// `Final angle` (rotation table column)
    pub col_final_angle: &'static str,
    /// `Confidence` (rotation table column)
    pub col_confidence: &'static str,
    /// `Method` (rotation table column)
    pub col_method: &'static str,
    /// `text-vote` (engine method code — identical in all languages)
    pub method_text_vote: &'static str,
    /// `osd` (engine method code — identical in all languages)
    pub method_osd: &'static str,
    /// `osd-retry` (engine method code — identical in all languages;
    /// the 300 dpi retry of a weak page reached the threshold)
    pub method_osd_retry: &'static str,
    /// `osd-majority` (weak page rotated by the file's confident
    /// majority angle — the outcome word is translated)
    pub method_osd_majority: &'static str,
    /// `unchanged`
    pub method_unchanged: &'static str,
    /// `failed`
    pub method_failed: &'static str,
    /// The `pdf_core::TESSERACT_MISSING_MESSAGE` wording, repeated
    /// verbatim in English so the options panel and the Run blocker
    /// show it in the interface language.
    pub tesseract_missing: &'static str,
    /// `Pages` (M15: heading over the all-pages thumbnail grid)
    pub pages_heading: &'static str,
    /// `Page {}` (M15: caption under one page thumbnail)
    pub page_thumb_label: &'static str,
    /// `What do you want to do with "{}"?` (M15: Home tool chooser)
    pub choose_tool_heading: &'static str,
    /// `Pick a tool — your file will be carried over to it.`
    pub choose_tool_sub: &'static str,
    /// `Settings` (M15: the settings screen heading)
    pub settings_heading: &'static str,
    /// `Language`
    pub settings_language: &'static str,
    /// `Default output folder`
    pub settings_output_folder: &'static str,
    /// `Same folder as the input file`
    pub settings_output_folder_default: &'static str,
    /// `Use the input file's folder`
    pub settings_use_input_folder: &'static str,
    /// `Update channel`
    pub settings_update_channel: &'static str,
    /// `Stable`
    pub settings_channel_stable: &'static str,
    /// `Beta`
    pub settings_channel_beta: &'static str,
    /// `Theme` (M16)
    pub settings_theme: &'static str,
    /// `Dark` (M16)
    pub settings_theme_dark: &'static str,
    /// `Light` (M16)
    pub settings_theme_light: &'static str,
    /// `Clear recent files`
    pub settings_clear_recents: &'static str,
    /// `Recent files cleared.`
    pub settings_recents_cleared: &'static str,
    /// `Reset settings`
    pub settings_reset: &'static str,
    /// `Text recognition engine (Tesseract)`
    pub settings_tesseract: &'static str,
    /// `Found: {}`
    pub settings_tesseract_found: &'static str,
    /// `Not found — Auto-Rotate and OCR need it. Reinstall the app
    /// to restore it.`
    pub settings_tesseract_missing: &'static str,
    /// `Page thumbnails: {} of {} pages, rendered through pdf-core
    /// (PDFium).`
    pub thumbs_rendered: &'static str,
    /// `Page thumbnails unavailable: {}.`
    pub thumbs_unavailable: &'static str,
    /// `Scans every page first to find its angle, then rotates all
    /// pages in one save.` (M15: Auto-Rotate flow note)
    pub rotate_auto_expl: &'static str,
    /// M17 — Split panel: `By page ranges`
    pub split_mode_ranges: &'static str,
    /// M17 — Split panel: `Every N pages`
    pub split_mode_fixed: &'static str,
    /// M17 — Split panel: `Every page separately`
    pub split_mode_every: &'static str,
    /// M17 — Split panel: `By maximum file size`
    pub split_mode_max_size: &'static str,
    /// M17 — Split panel: `Page range (e.g. 1-3, 5):`
    pub split_range_label: &'static str,
    /// M17 — Split panel: `Add range`
    pub split_range_add: &'static str,
    /// M17 — Split panel: `Merge all ranges into one file`
    pub split_merge_ranges: &'static str,
    /// M17 — Split panel: `Pages per file:`
    pub split_fixed_label: &'static str,
    /// M17 — Split panel: `Maximum file size:`
    pub split_max_size_label: &'static str,
    /// M17 — Split panel: `Compress each output file`
    pub split_compress: &'static str,
    /// M17 — Split run blocker: `Enter at least one page range.`
    pub split_no_ranges: &'static str,
    /// M17 — Split warning: `Pages not in any output: {}`
    /// (`{}` = page list)
    pub split_unselected: &'static str,
    /// M17 — Split run blocker: `Pages per file must be a whole
    /// number of at least 1.`
    pub split_invalid_fixed: &'static str,
    /// M17 — Split run blocker: `Maximum file size must be a number
    /// above 0.`
    pub split_invalid_max_size: &'static str,
    /// M17 — Organize editor heading: `Page editor`
    pub organize_editor_heading: &'static str,
    /// M17 — Organize editor explainer: drag to move, click to
    /// select, insert a blank page after the selected page.
    pub organize_editor_expl: &'static str,
    /// M17 — Organize editor: `Insert blank page`
    pub organize_insert_blank: &'static str,
    /// M17 — Organize editor: `Undo`
    pub organize_undo: &'static str,
    /// M17 — Organize editor: `Reset`
    pub organize_reset: &'static str,
    /// M17 — Organize editor cell: `Rotate`
    pub organize_rotate: &'static str,
    /// M17 — Organize editor cell: `Duplicate`
    pub organize_duplicate: &'static str,
    /// M17 — Organize editor cell: `Delete`
    pub organize_delete: &'static str,
    /// M17 — Organize editor cell label for a blank entry: `Blank`
    pub organize_blank_label: &'static str,
    /// M17 — Organize run blocker: `All pages were deleted — add
    /// pages back or reset to run.`
    pub organize_all_deleted: &'static str,
    /// M18 — Compress panel: `Quality level`
    pub compress_mode_quality: &'static str,
    /// M18 — Compress panel: `Target size`
    pub compress_mode_target: &'static str,
    /// M18 — Compress panel: `High (best quality)`
    pub compress_high: &'static str,
    /// M18 — Compress panel: `Medium`
    pub compress_medium: &'static str,
    /// M18 — Compress panel: `Low (smallest file)`
    pub compress_low: &'static str,
    /// M18 — Compress panel: `Custom`
    pub compress_custom: &'static str,
    /// M18 — Compress panel: `Quality:`
    pub compress_quality_label: &'static str,
    /// M18 — Compress panel: `Maximum image resolution:`
    pub compress_dpi_label: &'static str,
    /// M18 — Compress panel: `Remove unused objects`
    pub compress_remove_unused: &'static str,
    /// M18 — Compress panel: `Keep document metadata`
    pub compress_keep_metadata: &'static str,
    /// M18 — Compress panel: `Keep embedded files`
    pub compress_keep_attachments: &'static str,
    /// M18 — Compress panel: `Target file size:`
    pub compress_target_label: &'static str,
    /// M18 — Merge panel: `Sort A–Z`
    pub merge_sort_az: &'static str,
    /// M18 — Merge panel: `Pages and rotation per file:`
    pub merge_pages_heading: &'static str,
    /// M18 — Merge panel: `Empty means all pages (e.g. 1-3, 5).`
    pub merge_pages_hint: &'static str,
    /// M18 — Rotate panel: `Pages (e.g. 1-3, 5; empty = all):`
    pub rotate_pages_label: &'static str,
    /// M18 — Rotate panel: `Apply to:`
    pub rotate_scope_label: &'static str,
    /// M18 — Rotate panel: `All pages`
    pub rotate_scope_all: &'static str,
    /// M18 — Rotate panel: `Portrait pages only`
    pub rotate_scope_portrait: &'static str,
    /// M18 — Rotate panel: `Landscape pages only`
    pub rotate_scope_landscape: &'static str,
    /// M18 — Rotate panel: `Per page (set each page's angle)`
    pub rotate_per_page: &'static str,
    /// M18 — Rotate panel: `Set all pages to the angle above`
    pub rotate_set_all: &'static str,
    /// M18 — Rotate panel: `Portrait pages to the angle above`
    pub rotate_set_portrait: &'static str,
    /// M18 — Rotate panel: `Landscape pages to the angle above`
    pub rotate_set_landscape: &'static str,
    /// M18 — Images-to-PDF panel: `Page size:`
    pub images_page_size_label: &'static str,
    /// M18 — Images-to-PDF panel: `Fit to image`
    pub images_size_fit: &'static str,
    /// M18 — Images-to-PDF panel: `A4` (standard name, same in all languages)
    pub images_size_a4: &'static str,
    /// M18 — Images-to-PDF panel: `US Letter` (standard name, same in all languages)
    pub images_size_letter: &'static str,
    /// M18 — Images-to-PDF panel: `Orientation:`
    pub images_orientation_label: &'static str,
    /// M18 — Images-to-PDF panel: `Portrait`
    pub images_portrait: &'static str,
    /// M18 — Images-to-PDF panel: `Landscape`
    pub images_landscape: &'static str,
    /// M18 — Images-to-PDF panel: `Margins:`
    pub images_margin_label: &'static str,
    /// M18 — Images-to-PDF panel: `No margins`
    pub images_margin_none: &'static str,
    /// M18 — Images-to-PDF panel: `Small`
    pub images_margin_small: &'static str,
    /// M18 — Images-to-PDF panel: `Big`
    pub images_margin_big: &'static str,
    /// M18 — Images-to-PDF panel: `Image fit:`
    pub images_fit_label: &'static str,
    /// M18 — Images-to-PDF panel: `Fit (whole image visible)`
    pub images_fit_fit: &'static str,
    /// M18 — Images-to-PDF panel: `Fill (covers the page)`
    pub images_fit_fill: &'static str,
    /// M18 — Images-to-PDF panel: `Rotation per file:`
    pub images_rotation_heading: &'static str,
    /// M18 — PDF-to-Images panel: `Mode:`
    pub pdf_images_mode_label: &'static str,
    /// M18 — PDF-to-Images panel: `Render pages as images`
    pub pdf_images_mode_render: &'static str,
    /// M18 — PDF-to-Images panel: `Extract embedded images`
    pub pdf_images_mode_extract: &'static str,
    /// M18 — PDF-to-Images panel: `Quality preset:`
    pub pdf_images_quality_preset_label: &'static str,
    /// M18 — PDF-to-Images panel: `Normal`
    pub pdf_images_quality_normal: &'static str,
    /// M18 — PDF-to-Images panel: `Recommended`
    pub pdf_images_quality_recommended: &'static str,
    /// M18 — PDF-to-Images panel: `High`
    pub pdf_images_quality_high: &'static str,
    /// M18 — Protect panel: `Allowed actions:`
    pub protect_restrictions_heading: &'static str,
    /// M18 — Protect panel: `Allow printing`
    pub protect_allow_print: &'static str,
    /// M18 — Protect panel: `Allow modifying`
    pub protect_allow_modify: &'static str,
    /// M18 — Protect panel: `Allow copying text and images`
    pub protect_allow_copy: &'static str,
    /// M18 — Protect panel: `Allow comments and annotations`
    pub protect_allow_annotate: &'static str,
    /// M18 — Protect panel: `Allow filling in forms`
    pub protect_allow_fill: &'static str,
    /// M18 — Protect panel: `Allow text extraction for accessibility`
    pub protect_allow_accessibility: &'static str,
    /// M18 — Protect panel: `Allow assembling (insert, rotate, delete pages)`
    pub protect_allow_assemble: &'static str,
    /// M19 — `Font:`
    pub font_label: &'static str,
    /// M19 — `Font size:`
    pub font_size_label: &'static str,
    /// M19 — `Small`
    pub size_small: &'static str,
    /// M19 — `Medium`
    pub size_medium: &'static str,
    /// M19 — `Large`
    pub size_large: &'static str,
    /// M19 — `Text colour:`
    pub text_color_label: &'static str,
    /// M19 — `Background colour:`
    pub bg_color_label: &'static str,
    /// M19 — `No background`
    pub bg_none: &'static str,
    /// M19 — `Text shadow`
    pub text_shadow: &'static str,
    /// M19 — `Opacity:`
    pub opacity_label: &'static str,
    /// M19 — `Top`
    pub pos_top: &'static str,
    /// M19 — `Bottom`
    pub pos_bottom: &'static str,
    /// M19 — `Left`
    pub pos_left: &'static str,
    /// M19 — `Centre`
    pub pos_center: &'static str,
    /// M19 — `Right`
    pub pos_right: &'static str,
    /// M19 — `Pages (empty = all pages):`
    pub pages_optional_label: &'static str,
    /// M19 — `Pages (for example 1-3, 5):`
    pub pages_required_label: &'static str,
    /// M19 — `Watermark type:`
    pub watermark_kind_label: &'static str,
    /// M19 — `Text watermark`
    pub watermark_kind_text: &'static str,
    /// M19 — `Image watermark`
    pub watermark_kind_image: &'static str,
    /// M19 — `Watermark text:`
    pub watermark_text_label: &'static str,
    /// M19 — `Watermark image:`
    pub watermark_image_label: &'static str,
    /// M19 — `Choose image…`
    pub watermark_choose_image: &'static str,
    /// M19 — `No image chosen yet.`
    pub watermark_no_image: &'static str,
    /// M19 — `Transparency:`
    pub watermark_transparency_label: &'static str,
    /// M19 — `No transparency`
    pub watermark_transparency_none: &'static str,
    /// M19 — `Custom`
    pub watermark_transparency_custom: &'static str,
    /// M19 — `Position:`
    pub watermark_position_label: &'static str,
    /// M19 — `Mosaic (repeat across the page)`
    pub watermark_position_mosaic: &'static str,
    /// M19 — `Rotation:`
    pub watermark_rotation_label: &'static str,
    /// M19 — `Layer:`
    pub watermark_layer_label: &'static str,
    /// M19 — `Over the page content`
    pub watermark_layer_over: &'static str,
    /// M19 — `Below the page content`
    pub watermark_layer_under: &'static str,
    /// M19 — `All pages`
    pub watermark_scope_all: &'static str,
    /// M19 — `Page range:`
    pub watermark_scope_pages: &'static str,
    /// M19 — `First page only`
    pub watermark_scope_first: &'static str,
    /// M19 — `All pages except the first`
    pub watermark_scope_all_but_first: &'static str,
    /// M19 — `Type the watermark text first.`
    pub watermark_need_text: &'static str,
    /// M19 — `Choose a watermark image first.`
    pub watermark_need_image: &'static str,
    /// M19 — `Pages:`
    pub pagenum_mode_label: &'static str,
    /// M19 — `Single page`
    pub pagenum_single: &'static str,
    /// M19 — `Facing pages`
    pub pagenum_facing: &'static str,
    /// M19 — `First page is a cover (do not number it)`
    pub pagenum_cover: &'static str,
    /// M19 — `Margin:`
    pub pagenum_margin_label: &'static str,
    /// M19 — `Small`
    pub pagenum_margin_small: &'static str,
    /// M19 — `Recommended`
    pub pagenum_margin_recommended: &'static str,
    /// M19 — `Big`
    pub pagenum_margin_big: &'static str,
    /// M19 — `First number:`
    pub pagenum_start_label: &'static str,
    /// M19 — `Number format:`
    pub pagenum_format_label: &'static str,
    /// M19 — `Only the number`
    pub pagenum_format_digits: &'static str,
    /// M19 — `Page {n}`
    pub pagenum_format_page_n: &'static str,
    /// M19 — `Page {n} of {p}`
    pub pagenum_format_page_n_of_p: &'static str,
    /// M19 — `Custom`
    pub pagenum_format_custom: &'static str,
    /// M19 — `Custom text (use {n} for the page number, {p} for the total):`
    pub pagenum_custom_label: &'static str,
    /// M19 — `Type the custom number text first.`
    pub pagenum_need_custom: &'static str,
    /// M19 — `The first number must be a whole number.`
    pub pagenum_bad_start: &'static str,
    /// M19 — `Choose the pages to delete first.`
    pub delete_no_pages: &'static str,
    /// M19 — `Deleting every page would leave an empty document.`
    pub delete_all_pages: &'static str,
    /// M19 — `Output:`
    pub extract_mode_label: &'static str,
    /// M19 — `One file with all selected pages`
    pub extract_mode_one: &'static str,
    /// M19 — `One file per page`
    pub extract_mode_per_page: &'static str,
    /// M19 — `Choose the pages to extract first.`
    pub extract_no_pages: &'static str,
    /// M26 — `Insert blank pages:`
    pub blank_position_label: &'static str,
    /// M26 — `At the start`
    pub blank_pos_start: &'static str,
    /// M26 — `Before page:`
    pub blank_pos_before: &'static str,
    /// M26 — `After page:`
    pub blank_pos_after: &'static str,
    /// M26 — `At the end`
    pub blank_pos_end: &'static str,
    /// M26 — `Number of blank pages:`
    pub blank_count_label: &'static str,
    /// M26 — `Blank page size:`
    pub blank_size_label: &'static str,
    /// M26 — `Same size as the neighbouring page`
    pub blank_size_neighbour: &'static str,
    /// M26 — `The page number must be a whole number from 1 to the last page.`
    pub blank_bad_page: &'static str,
    /// M26 — `The number of blank pages must be a whole number from 1 to 1000.`
    pub blank_bad_count: &'static str,
    /// M26 — `Pages taken from each file in turn:`
    pub mix_step_label: &'static str,
    /// M26 — `When a file runs out of pages:`
    pub mix_exhausted_label: &'static str,
    /// M26 — `Continue with the remaining files`
    pub mix_continue: &'static str,
    /// M26 — `Stop (leave out the remaining pages)`
    pub mix_stop: &'static str,
    /// M26 — `The number of pages per turn must be a whole number from 1 to 10000.`
    pub mix_bad_step: &'static str,
    /// M19 — `Top margin (mm):`
    pub crop_top_label: &'static str,
    /// M19 — `Bottom margin (mm):`
    pub crop_bottom_label: &'static str,
    /// M19 — `Left margin (mm):`
    pub crop_left_label: &'static str,
    /// M19 — `Right margin (mm):`
    pub crop_right_label: &'static str,
    /// M19 — `The same crop is applied to every selected page.`
    pub crop_same_note: &'static str,
    /// M19 — `Margins must be numbers 0 or larger.`
    pub crop_bad_margin: &'static str,
    /// M19 — `Header text:`
    pub header_label: &'static str,
    /// M19 — `Footer text:`
    pub footer_label: &'static str,
    /// M19 — `Header position:`
    pub header_pos_label: &'static str,
    /// M19 — `Footer position:`
    pub footer_pos_label: &'static str,
    /// M19 — `Margin from the edge (mm):`
    pub header_footer_margin_label: &'static str,
    /// M19 — `Different first page (no header or footer on page 1)`
    pub header_footer_different_first: &'static str,
    /// M19 — `Type a header or footer text first.`
    pub header_footer_need_text: &'static str,
    /// M19 — `The margin must be a number 0 or larger.`
    pub header_footer_bad_margin: &'static str,
    /// M19 — `That colour is not a #RRGGBB colour.`
    pub bad_color: &'static str,
    /// M20 — Office panel: `Office engine (LibreOffice)`
    pub office_engine_heading: &'static str,
    /// M20 — Office panel: `LibreOffice is ready ({}).`
    pub office_engine_ready: &'static str,
    /// M20 — Office panel: `LibreOffice is not installed yet. Office tools need it.`
    pub office_engine_missing: &'static str,
    /// M20 — Office panel: `Download size: {}`
    pub office_download_size: &'static str,
    /// M20 — Office panel: `Download LibreOffice`
    pub office_download_button: &'static str,
    /// M20 — Office panel: `Try downloading again`
    pub office_download_retry: &'static str,
    /// M20 — Office panel: `Downloading LibreOffice… {}`
    pub office_downloading: &'static str,
    /// M20 — Office panel: `LibreOffice downloaded. Installing…`
    pub office_download_done: &'static str,
    /// M20 — Office panel: `The download failed: {}`
    pub office_download_failed: &'static str,
    /// M20 — Office panel: `The installer needs administrator permission on Windows.`
    pub office_install_note: &'static str,
    /// M20 — Office panel: `Check for updates`
    pub office_update_check: &'static str,
    /// M20 — Office panel: `A newer LibreOffice version is available: {}.`
    pub office_update_available: &'static str,
    /// M20 — Office panel: `You have the latest pinned version ({}).`
    pub office_update_latest: &'static str,
    /// M20 — Office panel: `LibreOffice is free software (MPL-2.0 / LGPLv3+). Licences: Settings > About.` (no arrow glyph: U+2192 is not in the bundled font, see app.rs FONT COVERAGE).
    pub office_licence_note: &'static str,
    /// M20 — PDF-to-Office panel: `Recognise text first (OCR)`
    pub office_ocr_label: &'static str,
    /// M20 — PDF-to-Excel panel: `Layout:`
    pub excel_layout_label: &'static str,
    /// M20 — PDF-to-Excel panel: `One sheet`
    pub excel_layout_one: &'static str,
    /// M20 — PDF-to-Excel panel: `One sheet per page`
    pub excel_layout_multiple: &'static str,
    /// M20 — Office panel: `Install LibreOffice first — Office tools are unavailable until then.`
    pub office_not_ready: &'static str,
    /// M20 — PDF/A panel: `PDF/A level:`
    pub pdfa_level_label: &'static str,
    /// M20 — PDF/A panel: `Allow a lower level if the chosen one is not possible`
    pub pdfa_allow_downgrade: &'static str,
    /// M20 — HTML panel: `Source:`
    pub html_source_label: &'static str,
    /// M20 — HTML panel: `Web address (URL)`
    pub html_source_url: &'static str,
    /// M20 — HTML panel: `HTML file`
    pub html_source_file: &'static str,
    /// M20 — HTML panel: `Pasted HTML`
    pub html_source_paste: &'static str,
    /// M20 — HTML panel: `Web address:`
    pub html_url_label: &'static str,
    /// M20 — HTML panel: `HTML code:`
    pub html_paste_label: &'static str,
    /// M20 — HTML panel: `Load this page`
    pub html_fetch_button: &'static str,
    /// M20 — HTML panel: `Paper size:`
    pub html_page_size_label: &'static str,
    /// M20 — HTML panel: `Orientation:`
    pub html_orientation_label: &'static str,
    /// M20 — HTML panel: `Portrait`
    pub html_orientation_portrait: &'static str,
    /// M20 — HTML panel: `Landscape`
    pub html_orientation_landscape: &'static str,
    /// M20 — HTML panel: `Margins:`
    pub html_margin_label: &'static str,
    /// M20 — HTML panel: `No margins`
    pub html_margin_none: &'static str,
    /// M20 — HTML panel: `Small (10 mm)`
    pub html_margin_small: &'static str,
    /// M20 — HTML panel: `Big (25 mm)`
    pub html_margin_big: &'static str,
    /// M20 — HTML panel: `Single long page (no page breaks)`
    pub html_single_long: &'static str,
    /// M20 — HTML panel: `Enter a web address, choose an HTML file, or paste HTML first.`
    pub html_need_input: &'static str,
    /// M20 — HTML panel: `That web address could not be loaded: {}`
    pub html_bad_url: &'static str,
    /// M21 — `Text to redact`
    pub redact_search_label: &'static str,
    /// M21 — `Match case`
    pub redact_match_case: &'static str,
    /// M21 — `Also find phone numbers`
    pub redact_find_phone: &'static str,
    /// M21 — `Also find email addresses`
    pub redact_find_email: &'static str,
    /// M21 — `Redact whole pages`
    pub redact_whole_page: &'static str,
    /// M21 — `Draw a rectangle to redact`
    pub redact_rect_heading: &'static str,
    /// M21 — `Add rectangle`
    pub redact_add_rect: &'static str,
    /// M21 — `Preview matches`
    pub redact_preview_button: &'static str,
    /// M21 — `No matches yet — press Preview matches to search the file.`
    pub redact_preview_empty: &'static str,
    /// M21 — `View mode`
    pub compare_mode_label: &'static str,
    /// M21 — `Side-by-side`
    pub compare_side_by_side: &'static str,
    /// M21 — `Content overlay`
    pub compare_overlay: &'static str,
    /// M21 — `Sensitivity`
    pub compare_sensitivity: &'static str,
    /// M21 — `Repair has no options — it recovers what it can from the damaged file.`
    pub repair_no_options_note: &'static str,
    /// M21 — `Scans come from image files here — a hardware scanner (WIA/TWAIN) is not connected in this version.`
    pub scan_note: &'static str,
    /// M21 — `Add to the page`
    pub edit_add_heading: &'static str,
    /// M21 — `What to add`
    pub edit_kind_label: &'static str,
    /// M21 — `Text to add`
    pub edit_text_label: &'static str,
    /// M21 — `Add`
    pub edit_add_item: &'static str,
    /// M21 — `Clear all added content`
    pub edit_clear_all: &'static str,
    /// M21 — `Fill in form fields`
    pub edit_form_heading: &'static str,
    /// M21 — `Detect form fields`
    pub edit_detect_fields: &'static str,
    /// M21 — `Signature type`
    pub sign_kind_label: &'static str,
    /// M21 — `Type`
    pub sign_type: &'static str,
    /// M21 — `Draw`
    pub sign_draw: &'static str,
    /// M21 — `Upload image`
    pub sign_upload: &'static str,
    /// M21 — `Your name`
    pub sign_name_label: &'static str,
    /// M21 — `Handwriting font`
    pub sign_font_label: &'static str,
    /// M21 — `Signature colour`
    pub sign_color_label: &'static str,
    /// M21 — `Fields`
    pub sign_fields_heading: &'static str,
    /// M21 — `Add field`
    pub sign_add_field: &'static str,
    /// M21 — `Clear drawing`
    pub sign_clear_pad: &'static str,
    /// M21 — `A visible signature only — not a cryptographic digital signature.`
    pub sign_note: &'static str,
    /// M21 — `Edit only adds content — the original text is never changed.`
    pub edit_note: &'static str,
    /// M21 — `Page`
    pub pos_page: &'static str,
    /// M21 — `X position (mm)`
    pub pos_x: &'static str,
    /// M21 — `Y position (mm)`
    pub pos_y: &'static str,
    /// M21 — `Width (mm)`
    pub pos_w: &'static str,
    /// M21 — `Height (mm)`
    pub pos_h: &'static str,
    /// M21 — `Font`
    pub edit_font_label: &'static str,
    /// M21 — `Size (pt)`
    pub edit_size_label: &'static str,
    /// M21 — `Colour`
    pub edit_color_label: &'static str,
    /// M21 — `Type text to redact, turn on phone/email search, add a rectangle, or redact whole pages.`
    pub redact_need_work: &'static str,
    /// M21 — `Add text, an image, a shape or a drawing first — or fill in a form field.`
    pub edit_need_work: &'static str,
    /// M21 — `Type, draw or upload a signature first — or add a field.`
    pub sign_need_work: &'static str,
    /// M22 — `Certificate (.pfx / .p12 / .pem):`
    pub digisign_cert_label: &'static str,
    /// M22 — `Choose certificate…`
    pub digisign_choose_cert: &'static str,
    /// M22 — `Certificate password:`
    pub digisign_password_label: &'static str,
    /// M22 — `Reason (optional):`
    pub digisign_reason_label: &'static str,
    /// M22 — `Location (optional):`
    pub digisign_location_label: &'static str,
    /// M22 — `Add a visible signature mark on the page`
    pub digisign_visible_label: &'static str,
    /// M22 — `Digital signature (X.509): …`
    pub digisign_note: &'static str,
    /// M22 — `Invite others to sign (local request file)`
    pub digisign_invite_heading: &'static str,
    /// M22 — `Invitee e-mails (comma-separated):`
    pub digisign_invite_emails_label: &'static str,
    /// M22 — `Message (optional):`
    pub digisign_invite_message_label: &'static str,
    /// M22 — `This app is offline: …`
    pub digisign_invite_note: &'static str,
    /// M22 — `Checks the digital signatures …`
    pub validate_note: &'static str,
    /// M22 — `Also remove document metadata (title, author, …)`
    pub redact_metadata_label: &'static str,
    /// M22 — `Drag the signature on the preview`
    pub sign_drag_heading: &'static str,
    /// M22 — `Drag the box to move the signature; the X/Y fields update.`
    pub sign_drag_note: &'static str,
    /// M21 — `Image`
    pub edit_kind_image: &'static str,
    /// M21 — `Rectangle`
    pub edit_kind_rect: &'static str,
    /// M21 — `Ellipse`
    pub edit_kind_ellipse: &'static str,
    /// M21 — `Line`
    pub edit_kind_line: &'static str,
    /// M21 — `Arrow`
    pub edit_kind_arrow: &'static str,
    /// M21 — `Freehand`
    pub edit_kind_freehand: &'static str,
    /// M21 — `Highlight`
    pub edit_kind_highlight: &'static str,
    /// M21 — `White-out`
    pub edit_kind_whiteout: &'static str,
    /// M21 — `Full name`
    pub sign_field_fullname: &'static str,
    /// M21 — `Initials`
    pub sign_field_initials: &'static str,
    /// M21 — `Date`
    pub sign_field_date: &'static str,
    /// M21 — `Custom text`
    pub sign_field_text: &'static str,
}

const APP_EN: AppStrings = AppStrings {
    job_still_running: "A job is still running — cancel it before leaving this page.",
    tool_not_built_m9: "{} is not built yet — it arrives with M9.",
    done_files: "Done — {} files are ready below.",
    done_one: "Done — your file is ready below.",
    cancelled_notice: "Cancelled — nothing was changed. Ready to run again.",
    save_copy_as: "Saved a copy as \"{}\".",
    save_copy_failed: "Could not save a copy there.",
    cannot_use_here: "\"{}\" cannot be used here — this tool accepts {}.",
    dropped_pdfs_notice: "Dropped PDFs were added to Merge. (The file-type sheet of ui-spec §7.3 is not built yet.)",
    palette_hint: "Type what you want to do…  (Esc to close)",
    no_tool_matches: "No tool matches \"{}\".",
    did_you_mean: "Did you mean:",
    browse_all_tools: "Browse all tools",
    status_home: "{} tools · Offline — files stay on this computer",
    ready: "Ready",
    recent_files_heading: "Recent Files",
    could_not_open_file: "Could not open the file with its default app.",
    could_not_open_folder: "Could not open the folder.",
    rotate_auto: "Auto-Rotate (detect each page)",
    rotate_manual: "Manual turn",
    rotate_cw90: "90° clockwise",
    rotate_ccw90: "90° counter-clockwise",
    rotate_180: "180°",
    resolution_label: "Resolution:",
    dpi_suffix: " dpi",
    jpeg_quality_label: "JPEG quality:",
    percent_suffix: "%",
    new_password: "New password:",
    confirm_password: "Confirm password:",
    passwords_do_not_match: "The two passwords do not match.",
    permissions_password: "Permissions password (optional):",
    current_password_if_protected: "Current password (if the file is already protected):",
    aes256_recommended: "AES-256 (recommended)",
    aes128: "AES-128",
    current_password: "Current password:",
    tesseract_not_installed: "Tesseract is not installed, so OCR cannot run on this machine.",
    document_languages: "Document languages:",
    output_heading: "Output",
    output_folder_heading: "Output folder:",
    choose_folder: "Choose folder…",
    try_again: "Try again",
    rotation_results_heading: "Rotation results:",
    col_page: "Page",
    col_file: "File",
    col_final_angle: "Final angle",
    col_confidence: "Confidence",
    col_method: "Method",
    method_text_vote: "text-vote",
    method_osd: "osd",
    method_osd_retry: "osd-retry",
    method_osd_majority: "osd-majority",
    method_unchanged: "unchanged",
    method_failed: "failed",
    tesseract_missing: "Tesseract is missing, so Auto-Rotate cannot detect page orientation. The app bundles Tesseract — reinstall the app to restore it, or install Tesseract and add it to your PATH.",
    pages_heading: "Pages",
    page_thumb_label: "Page {}",
    choose_tool_heading: "What do you want to do with \"{}\"?",
    choose_tool_sub: "Pick a tool — your file will be carried over to it.",
    settings_heading: "Settings",
    settings_language: "Language",
    settings_output_folder: "Default output folder",
    settings_output_folder_default: "Same folder as the input file",
    settings_use_input_folder: "Use the input file's folder",
    settings_update_channel: "Update channel",
    settings_channel_stable: "Stable",
    settings_channel_beta: "Beta",
    settings_theme: "Theme",
    settings_theme_dark: "Dark",
    settings_theme_light: "Light",
    settings_clear_recents: "Clear recent files",
    settings_recents_cleared: "Recent files cleared.",
    settings_reset: "Reset settings",
    settings_tesseract: "Text recognition engine (Tesseract)",
    settings_tesseract_found: "Found: {}",
    settings_tesseract_missing: "Not found — Auto-Rotate and OCR need it. Reinstall the app to restore it.",
    thumbs_rendered: "Page thumbnails: {} of {} pages, rendered through pdf-core (PDFium).",
    thumbs_unavailable: "Page thumbnails unavailable: {}.",
    rotate_auto_expl: "Scans every page first to find its angle, then rotates all pages in one save.",
    split_mode_ranges: "By page ranges",
    split_mode_fixed: "Every N pages",
    split_mode_every: "Every page separately",
    split_mode_max_size: "By maximum file size",
    split_range_label: "Page range (e.g. 1-3, 5):",
    split_range_add: "Add range",
    split_merge_ranges: "Merge all ranges into one file",
    split_fixed_label: "Pages per file:",
    split_max_size_label: "Maximum file size:",
    split_compress: "Compress each output file",
    split_no_ranges: "Enter at least one page range.",
    split_unselected: "Pages not in any output: {}",
    split_invalid_fixed: "Pages per file must be a whole number of at least 1.",
    split_invalid_max_size: "Maximum file size must be a number above 0.",
    organize_editor_heading: "Page editor",
    organize_editor_expl: "Drag a page to move it. Click a page's number to select it, then insert a blank page after it.",
    organize_insert_blank: "Insert blank page",
    organize_undo: "Undo",
    organize_reset: "Reset",
    organize_rotate: "Rotate",
    organize_duplicate: "Duplicate",
    organize_delete: "Delete",
    organize_blank_label: "Blank",
    organize_all_deleted: "All pages were deleted — add pages back or reset to run.",
    compress_mode_quality: "Quality level",
    compress_mode_target: "Target size",
    compress_high: "High (best quality)",
    compress_medium: "Medium",
    compress_low: "Low (smallest file)",
    compress_custom: "Custom",
    compress_quality_label: "Quality:",
    compress_dpi_label: "Maximum image resolution:",
    compress_remove_unused: "Remove unused objects",
    compress_keep_metadata: "Keep document metadata",
    compress_keep_attachments: "Keep embedded files",
    compress_target_label: "Target file size:",
    merge_sort_az: "Sort A–Z",
    merge_pages_heading: "Pages and rotation per file:",
    merge_pages_hint: "Empty means all pages (e.g. 1-3, 5).",
    rotate_pages_label: "Pages (e.g. 1-3, 5; empty = all):",
    rotate_scope_label: "Apply to:",
    rotate_scope_all: "All pages",
    rotate_scope_portrait: "Portrait pages only",
    rotate_scope_landscape: "Landscape pages only",
    rotate_per_page: "Per page (set each page's angle)",
    rotate_set_all: "Set all pages to the angle above",
    rotate_set_portrait: "Portrait pages to the angle above",
    rotate_set_landscape: "Landscape pages to the angle above",
    images_page_size_label: "Page size:",
    images_size_fit: "Fit to image",
    images_size_a4: "A4",
    images_size_letter: "US Letter",
    images_orientation_label: "Orientation:",
    images_portrait: "Portrait",
    images_landscape: "Landscape",
    images_margin_label: "Margins:",
    images_margin_none: "No margins",
    images_margin_small: "Small",
    images_margin_big: "Big",
    images_fit_label: "Image fit:",
    images_fit_fit: "Fit (whole image visible)",
    images_fit_fill: "Fill (covers the page)",
    images_rotation_heading: "Rotation per file:",
    pdf_images_mode_label: "Mode:",
    pdf_images_mode_render: "Render pages as images",
    pdf_images_mode_extract: "Extract embedded images",
    pdf_images_quality_preset_label: "Quality preset:",
    pdf_images_quality_normal: "Normal",
    pdf_images_quality_recommended: "Recommended",
    pdf_images_quality_high: "High",
    protect_restrictions_heading: "Allowed actions:",
    protect_allow_print: "Allow printing",
    protect_allow_modify: "Allow modifying",
    protect_allow_copy: "Allow copying text and images",
    protect_allow_annotate: "Allow comments and annotations",
    protect_allow_fill: "Allow filling in forms",
    protect_allow_accessibility: "Allow text extraction for accessibility",
    protect_allow_assemble: "Allow assembling (insert, rotate, delete pages)",
    font_label: "Font:",
    font_size_label: "Font size:",
    size_small: "Small",
    size_medium: "Medium",
    size_large: "Large",
    text_color_label: "Text colour:",
    bg_color_label: "Background colour:",
    bg_none: "No background",
    text_shadow: "Text shadow",
    opacity_label: "Opacity:",
    pos_top: "Top",
    pos_bottom: "Bottom",
    pos_left: "Left",
    pos_center: "Centre",
    pos_right: "Right",
    pages_optional_label: "Pages (empty = all pages):",
    pages_required_label: "Pages (for example 1-3, 5):",
    watermark_kind_label: "Watermark type:",
    watermark_kind_text: "Text watermark",
    watermark_kind_image: "Image watermark",
    watermark_text_label: "Watermark text:",
    watermark_image_label: "Watermark image:",
    watermark_choose_image: "Choose image…",
    watermark_no_image: "No image chosen yet.",
    watermark_transparency_label: "Transparency:",
    watermark_transparency_none: "No transparency",
    watermark_transparency_custom: "Custom",
    watermark_position_label: "Position:",
    watermark_position_mosaic: "Mosaic (repeat across the page)",
    watermark_rotation_label: "Rotation:",
    watermark_layer_label: "Layer:",
    watermark_layer_over: "Over the page content",
    watermark_layer_under: "Below the page content",
    watermark_scope_all: "All pages",
    watermark_scope_pages: "Page range:",
    watermark_scope_first: "First page only",
    watermark_scope_all_but_first: "All pages except the first",
    watermark_need_text: "Type the watermark text first.",
    watermark_need_image: "Choose a watermark image first.",
    pagenum_mode_label: "Pages:",
    pagenum_single: "Single page",
    pagenum_facing: "Facing pages",
    pagenum_cover: "First page is a cover (do not number it)",
    pagenum_margin_label: "Margin:",
    pagenum_margin_small: "Small",
    pagenum_margin_recommended: "Recommended",
    pagenum_margin_big: "Big",
    pagenum_start_label: "First number:",
    pagenum_format_label: "Number format:",
    pagenum_format_digits: "Only the number",
    pagenum_format_page_n: "Page {n}",
    pagenum_format_page_n_of_p: "Page {n} of {p}",
    pagenum_format_custom: "Custom",
    pagenum_custom_label: "Custom text (use {n} for the page number, {p} for the total):",
    pagenum_need_custom: "Type the custom number text first.",
    pagenum_bad_start: "The first number must be a whole number.",
    delete_no_pages: "Choose the pages to delete first.",
    delete_all_pages: "Deleting every page would leave an empty document.",
    extract_mode_label: "Output:",
    extract_mode_one: "One file with all selected pages",
    extract_mode_per_page: "One file per page",
    extract_no_pages: "Choose the pages to extract first.",
    blank_position_label: "Insert blank pages:",
    blank_pos_start: "At the start",
    blank_pos_before: "Before page:",
    blank_pos_after: "After page:",
    blank_pos_end: "At the end",
    blank_count_label: "Number of blank pages:",
    blank_size_label: "Blank page size:",
    blank_size_neighbour: "Same size as the neighbouring page",
    blank_bad_page: "The page number must be a whole number from 1 to the last page.",
    blank_bad_count: "The number of blank pages must be a whole number from 1 to 1000.",
    mix_step_label: "Pages taken from each file in turn:",
    mix_exhausted_label: "When a file runs out of pages:",
    mix_continue: "Continue with the remaining files",
    mix_stop: "Stop (leave out the remaining pages)",
    mix_bad_step: "The number of pages per turn must be a whole number from 1 to 10000.",
    crop_top_label: "Top margin (mm):",
    crop_bottom_label: "Bottom margin (mm):",
    crop_left_label: "Left margin (mm):",
    crop_right_label: "Right margin (mm):",
    crop_same_note: "The same crop is applied to every selected page.",
    crop_bad_margin: "Margins must be numbers 0 or larger.",
    header_label: "Header text:",
    footer_label: "Footer text:",
    header_pos_label: "Header position:",
    footer_pos_label: "Footer position:",
    header_footer_margin_label: "Margin from the edge (mm):",
    header_footer_different_first: "Different first page (no header or footer on page 1)",
    header_footer_need_text: "Type a header or footer text first.",
    header_footer_bad_margin: "The margin must be a number 0 or larger.",
    bad_color: "That colour is not a #RRGGBB colour.",
    office_engine_heading: "Office engine (LibreOffice)",
    office_engine_ready: "LibreOffice is ready ({}).",
    office_engine_missing: "LibreOffice is not installed yet. Office tools need it.",
    office_download_size: "Download size: {}",
    office_download_button: "Download LibreOffice",
    office_download_retry: "Try downloading again",
    office_downloading: "Downloading LibreOffice… {}",
    office_download_done: "LibreOffice downloaded. Installing…",
    office_download_failed: "The download failed: {}",
    office_install_note: "The installer needs administrator permission on Windows.",
    office_update_check: "Check for updates",
    office_update_available: "A newer LibreOffice version is available: {}.",
    office_update_latest: "You have the latest pinned version ({}).",
    office_licence_note: "LibreOffice is free software (MPL-2.0 / LGPLv3+). Licences: Settings > About.",
    office_ocr_label: "Recognise text first (OCR)",
    excel_layout_label: "Layout:",
    excel_layout_one: "One sheet",
    excel_layout_multiple: "One sheet per page",
    office_not_ready: "Install LibreOffice first — Office tools are unavailable until then.",
    pdfa_level_label: "PDF/A level:",
    pdfa_allow_downgrade: "Allow a lower level if the chosen one is not possible",
    html_source_label: "Source:",
    html_source_url: "Web address (URL)",
    html_source_file: "HTML file",
    html_source_paste: "Pasted HTML",
    html_url_label: "Web address:",
    html_paste_label: "HTML code:",
    html_fetch_button: "Load this page",
    html_page_size_label: "Paper size:",
    html_orientation_label: "Orientation:",
    html_orientation_portrait: "Portrait",
    html_orientation_landscape: "Landscape",
    html_margin_label: "Margins:",
    html_margin_none: "No margins",
    html_margin_small: "Small (10 mm)",
    html_margin_big: "Big (25 mm)",
    html_single_long: "Single long page (no page breaks)",
    html_need_input: "Enter a web address, choose an HTML file, or paste HTML first.",
    html_bad_url: "That web address could not be loaded: {}",
    redact_search_label: "Text to redact",
    redact_match_case: "Match case",
    redact_find_phone: "Also find phone numbers",
    redact_find_email: "Also find email addresses",
    redact_whole_page: "Redact whole pages",
    redact_rect_heading: "Draw a rectangle to redact",
    redact_add_rect: "Add rectangle",
    redact_preview_button: "Preview matches",
    redact_preview_empty: "No matches yet — press Preview matches to search the file.",
    compare_mode_label: "View mode",
    compare_side_by_side: "Side-by-side",
    compare_overlay: "Content overlay",
    compare_sensitivity: "Sensitivity",
    repair_no_options_note: "Repair has no options — it recovers what it can from the damaged file.",
    scan_note: "Scans come from image files here — a hardware scanner (WIA/TWAIN) is not connected in this version.",
    edit_add_heading: "Add to the page",
    edit_kind_label: "What to add",
    edit_text_label: "Text to add",
    edit_add_item: "Add",
    edit_clear_all: "Clear all added content",
    edit_form_heading: "Fill in form fields",
    edit_detect_fields: "Detect form fields",
    sign_kind_label: "Signature type",
    sign_type: "Type",
    sign_draw: "Draw",
    sign_upload: "Upload image",
    sign_name_label: "Your name",
    sign_font_label: "Handwriting font",
    sign_color_label: "Signature colour",
    sign_fields_heading: "Fields",
    sign_add_field: "Add field",
    sign_clear_pad: "Clear drawing",
    sign_note: "A visible signature only — not a cryptographic digital signature.",
    edit_note: "Edit only adds content — the original text is never changed.",
    pos_page: "Page",
    pos_x: "X position (mm)",
    pos_y: "Y position (mm)",
    pos_w: "Width (mm)",
    pos_h: "Height (mm)",
    edit_font_label: "Font",
    edit_size_label: "Size (pt)",
    edit_color_label: "Colour",
    redact_need_work: "Type text to redact, turn on phone/email search, add a rectangle, or redact whole pages.",
    edit_need_work: "Add text, an image, a shape or a drawing first — or fill in a form field.",
    sign_need_work: "Type, draw or upload a signature first — or add a field.",
    digisign_cert_label: "Certificate (.pfx / .p12 / .pem):",
    digisign_choose_cert: "Choose certificate…",
    digisign_password_label: "Certificate password:",
    digisign_reason_label: "Reason (optional):",
    digisign_location_label: "Location (optional):",
    digisign_visible_label: "Add a visible signature mark on the page",
    digisign_note: "Digital signature (X.509): the app signs with your certificate — it never creates one for you. Your password is never stored.",
    digisign_invite_heading: "Invite others to sign (local request file)",
    digisign_invite_emails_label: "Invitee e-mails (comma-separated):",
    digisign_invite_message_label: "Message (optional):",
    digisign_invite_note: "This app is offline: it prepares a sign-request file you share yourself. It does not send invitations or track replies.",
    validate_note: "Checks the digital signatures in the file and writes a report. Revocation is not checked (offline).",
    redact_metadata_label: "Also remove document metadata (title, author, …)",
    sign_drag_heading: "Drag the signature on the preview",
    sign_drag_note: "Drag the box to move the signature; the X/Y fields update.",
    edit_kind_image: "Image",
    edit_kind_rect: "Rectangle",
    edit_kind_ellipse: "Ellipse",
    edit_kind_line: "Line",
    edit_kind_arrow: "Arrow",
    edit_kind_freehand: "Freehand",
    edit_kind_highlight: "Highlight",
    edit_kind_whiteout: "White-out",
    sign_field_fullname: "Full name",
    sign_field_initials: "Initials",
    sign_field_date: "Date",
    sign_field_text: "Custom text",
};

const APP_AR: AppStrings = AppStrings {
    job_still_running: "لا تزال هناك مهمة قيد التشغيل — ألغِها قبل مغادرة هذه الصفحة.",
    tool_not_built_m9: "{} غير مبنية بعد — ستصل مع M9.",
    done_files: "تم — {} ملفات جاهزة أدناه.",
    done_one: "تم — ملفك جاهز أدناه.",
    cancelled_notice: "تم الإلغاء — لم يتغيّر شيء. جاهز للتشغيل مجدداً.",
    save_copy_as: "تم حفظ نسخة باسم \"{}\".",
    save_copy_failed: "تعذّر حفظ نسخة هناك.",
    cannot_use_here: "لا يمكن استخدام \"{}\" هنا — هذه الأداة تقبل {}.",
    dropped_pdfs_notice: "أُضيفت ملفات PDF المُسقطة إلى الدمج. (ورقة أنواع الملفات في ui-spec §7.3 غير مبنية بعد.)",
    palette_hint: "اكتب ما تريد فعله… (Esc للإغلاق)",
    no_tool_matches: "لا توجد أداة تطابق \"{}\".",
    did_you_mean: "هل تقصد:",
    browse_all_tools: "تصفح كل الأدوات",
    status_home: "{} أداة · دون اتصال — تبقى الملفات على هذا الجهاز",
    ready: "جاهز",
    recent_files_heading: "الملفات الأخيرة",
    could_not_open_file: "تعذّر فتح الملف باستخدام التطبيق الافتراضي.",
    could_not_open_folder: "تعذّر فتح المجلد.",
    rotate_auto: "تدوير تلقائي (كشف كل صفحة)",
    rotate_manual: "تدوير يدوي",
    rotate_cw90: "90° باتجاه عقارب الساعة",
    rotate_ccw90: "90° عكس اتجاه عقارب الساعة",
    rotate_180: "180°",
    resolution_label: "الدقة:",
    dpi_suffix: " dpi",
    jpeg_quality_label: "جودة JPEG:",
    percent_suffix: "٪",
    new_password: "كلمة المرور الجديدة:",
    confirm_password: "تأكيد كلمة المرور:",
    passwords_do_not_match: "كلمتا المرور غير متطابقتين.",
    permissions_password: "كلمة مرور الأذونات (اختياري):",
    current_password_if_protected: "كلمة المرور الحالية (إذا كان الملف محمياً بالفعل):",
    aes256_recommended: "AES-256 (موصى به)",
    aes128: "AES-128",
    current_password: "كلمة المرور الحالية:",
    tesseract_not_installed: "Tesseract غير مثبّت، لذا لا يمكن تشغيل التعرف الضوئي على هذا الجهاز.",
    document_languages: "لغات المستند:",
    output_heading: "الإخراج",
    output_folder_heading: "مجلد الإخراج:",
    choose_folder: "اختر مجلداً…",
    try_again: "حاول مجدداً",
    rotation_results_heading: "نتائج التدوير:",
    col_page: "الصفحة",
    col_file: "الملف",
    col_final_angle: "الزاوية النهائية",
    col_confidence: "الثقة",
    col_method: "الطريقة",
    method_text_vote: "text-vote",
    method_osd: "osd",
    method_osd_retry: "osd-retry",
    method_osd_majority: "osd-بالأغلبية",
    method_unchanged: "دون تغيير",
    method_failed: "فشل",
    tesseract_missing: "Tesseract مفقود، لذا لا يمكن للتدوير التلقائي كشف اتجاه الصفحة. التطبيق يتضمن Tesseract — أعد تثبيت التطبيق لاستعادته، أو ثبّت Tesseract وأضفه إلى PATH.",
    pages_heading: "الصفحات",
    page_thumb_label: "صفحة {}",
    choose_tool_heading: "ماذا تريد أن تفعل بملف \"{}\"؟",
    choose_tool_sub: "اختر أداة — سيُنقل ملفك إليها.",
    settings_heading: "الإعدادات",
    settings_language: "اللغة",
    settings_output_folder: "مجلد الإخراج الافتراضي",
    settings_output_folder_default: "نفس مجلد ملف الإدخال",
    settings_use_input_folder: "استخدام مجلد ملف الإدخال",
    settings_update_channel: "قناة التحديث",
    settings_channel_stable: "مستقرة",
    settings_channel_beta: "تجريبية",
    settings_theme: "السمة",
    settings_theme_dark: "داكن",
    settings_theme_light: "فاتح",
    settings_clear_recents: "مسح الملفات الأخيرة",
    settings_recents_cleared: "تم مسح الملفات الأخيرة.",
    settings_reset: "إعادة تعيين الإعدادات",
    settings_tesseract: "محرك التعرف على النص (Tesseract)",
    settings_tesseract_found: "موجود: {}",
    settings_tesseract_missing: "غير موجود — التدوير التلقائي والتعرف الضوئي يحتاجانه. أعد تثبيت التطبيق لاستعادته.",
    thumbs_rendered: "صور مصغرة للصفحات: {} من {} صفحات، عُرضت عبر pdf-core ‏(PDFium)‏.",
    thumbs_unavailable: "الصور المصغرة للصفحات غير متاحة: {}.",
    rotate_auto_expl: "يفحص كل صفحة أولاً لمعرفة زاويتها، ثم يدوّر كل الصفحات دفعة واحدة عند الحفظ.",
    split_mode_ranges: "حسب نطاقات الصفحات",
    split_mode_fixed: "كل N صفحات",
    split_mode_every: "كل صفحة على حدة",
    split_mode_max_size: "حسب الحد الأقصى لحجم الملف",
    split_range_label: "نطاق الصفحات (مثال: 1-3، 5):",
    split_range_add: "أضف نطاقاً",
    split_merge_ranges: "ادمج كل النطاقات في ملف واحد",
    split_fixed_label: "الصفحات لكل ملف:",
    split_max_size_label: "الحد الأقصى لحجم الملف:",
    split_compress: "اضغط كل ملف ناتج",
    split_no_ranges: "أدخل نطاق صفحات واحداً على الأقل.",
    split_unselected: "صفحات ليست في أي ناتج: {}",
    split_invalid_fixed: "يجب أن يكون عدد الصفحات لكل ملف عدداً صحيحاً لا يقل عن 1.",
    split_invalid_max_size: "يجب أن يكون الحد الأقصى لحجم الملف رقماً أكبر من 0.",
    organize_editor_heading: "محرر الصفحات",
    organize_editor_expl: "اسحب صفحة لنقلها. انقر رقم صفحة لتحديدها، ثم أدرج صفحة فارغة بعدها.",
    organize_insert_blank: "أدرج صفحة فارغة",
    organize_undo: "تراجع",
    organize_reset: "إعادة تعيين",
    organize_rotate: "تدوير",
    organize_duplicate: "تكرار",
    organize_delete: "حذف",
    organize_blank_label: "فارغة",
    organize_all_deleted: "تم حذف كل الصفحات — أعد إضافة صفحات أو أعد التعيين للتشغيل.",
    compress_mode_quality: "مستوى الجودة",
    compress_mode_target: "الحجم المستهدف",
    compress_high: "عالٍ (أفضل جودة)",
    compress_medium: "متوسط",
    compress_low: "منخفض (أصغر ملف)",
    compress_custom: "مخصص",
    compress_quality_label: "الجودة:",
    compress_dpi_label: "أقصى دقة للصور:",
    compress_remove_unused: "إزالة العناصر غير المستخدمة",
    compress_keep_metadata: "الاحتفاظ ببيانات المستند",
    compress_keep_attachments: "الاحتفاظ بالملفات المضمّنة",
    compress_target_label: "حجم الملف المستهدف:",
    merge_sort_az: "ترتيب أ–ي",
    merge_pages_heading: "الصفحات والتدوير لكل ملف:",
    merge_pages_hint: "فارغ يعني كل الصفحات (مثال: 1-3، 5).",
    rotate_pages_label: "الصفحات (مثال: 1-3، 5؛ فارغ = الكل):",
    rotate_scope_label: "تطبيق على:",
    rotate_scope_all: "كل الصفحات",
    rotate_scope_portrait: "الصفحات العمودية فقط",
    rotate_scope_landscape: "الصفحات الأفقية فقط",
    rotate_per_page: "لكل صفحة (حدد زاوية كل صفحة)",
    rotate_set_all: "تعيين كل الصفحات إلى الزاوية أعلاه",
    rotate_set_portrait: "الصفحات العمودية إلى الزاوية أعلاه",
    rotate_set_landscape: "الصفحات الأفقية إلى الزاوية أعلاه",
    images_page_size_label: "حجم الصفحة:",
    images_size_fit: "ملاءمة للصورة",
    images_size_a4: "A4",
    images_size_letter: "US Letter",
    images_orientation_label: "الاتجاه:",
    images_portrait: "عمودي",
    images_landscape: "أفقي",
    images_margin_label: "الهوامش:",
    images_margin_none: "بدون هوامش",
    images_margin_small: "صغيرة",
    images_margin_big: "كبيرة",
    images_fit_label: "ملاءمة الصورة:",
    images_fit_fit: "ملاءمة (الصورة كاملة ظاهرة)",
    images_fit_fill: "ملء (يغطي الصفحة)",
    images_rotation_heading: "التدوير لكل ملف:",
    pdf_images_mode_label: "الوضع:",
    pdf_images_mode_render: "تحويل الصفحات إلى صور",
    pdf_images_mode_extract: "استخراج الصور المضمّنة",
    pdf_images_quality_preset_label: "إعداد الجودة المسبق:",
    pdf_images_quality_normal: "عادي",
    pdf_images_quality_recommended: "موصى به",
    pdf_images_quality_high: "عالٍ",
    protect_restrictions_heading: "الإجراءات المسموح بها:",
    protect_allow_print: "السماح بالطباعة",
    protect_allow_modify: "السماح بالتعديل",
    protect_allow_copy: "السماح بنسخ النص والصور",
    protect_allow_annotate: "السماح بالتعليقات والملاحظات",
    protect_allow_fill: "السماح بتعبئة النماذج",
    protect_allow_accessibility: "السماح باستخراج النص لذوي الاحتياجات الخاصة",
    protect_allow_assemble: "السماح بالتجميع (إدراج الصفحات وتدويرها وحذفها)",
    font_label: "الخط:",
    font_size_label: "حجم الخط:",
    size_small: "صغير",
    size_medium: "متوسط",
    size_large: "كبير",
    text_color_label: "لون النص:",
    bg_color_label: "لون الخلفية:",
    bg_none: "بدون خلفية",
    text_shadow: "ظل النص",
    opacity_label: "التعتيم:",
    pos_top: "أعلى",
    pos_bottom: "أسفل",
    pos_left: "يسار",
    pos_center: "وسط",
    pos_right: "يمين",
    pages_optional_label: "الصفحات (فارغ = كل الصفحات):",
    pages_required_label: "الصفحات (مثال: 1-3، 5):",
    watermark_kind_label: "نوع العلامة المائية:",
    watermark_kind_text: "علامة نصية",
    watermark_kind_image: "علامة بصورة",
    watermark_text_label: "نص العلامة المائية:",
    watermark_image_label: "صورة العلامة المائية:",
    watermark_choose_image: "اختر صورة…",
    watermark_no_image: "لم يتم اختيار صورة بعد.",
    watermark_transparency_label: "الشفافية:",
    watermark_transparency_none: "بدون شفافية",
    watermark_transparency_custom: "مخصص",
    watermark_position_label: "الموضع:",
    watermark_position_mosaic: "فسيفساء (تكرار عبر الصفحة)",
    watermark_rotation_label: "التدوير:",
    watermark_layer_label: "الطبقة:",
    watermark_layer_over: "فوق محتوى الصفحة",
    watermark_layer_under: "تحت محتوى الصفحة",
    watermark_scope_all: "كل الصفحات",
    watermark_scope_pages: "نطاق الصفحات:",
    watermark_scope_first: "الصفحة الأولى فقط",
    watermark_scope_all_but_first: "كل الصفحات ما عدا الأولى",
    watermark_need_text: "اكتب نص العلامة المائية أولاً.",
    watermark_need_image: "اختر صورة العلامة المائية أولاً.",
    pagenum_mode_label: "الصفحات:",
    pagenum_single: "صفحة مفردة",
    pagenum_facing: "صفحات متقابلة",
    pagenum_cover: "الصفحة الأولى غلاف (لا ترقّمها)",
    pagenum_margin_label: "الهامش:",
    pagenum_margin_small: "صغير",
    pagenum_margin_recommended: "موصى به",
    pagenum_margin_big: "كبير",
    pagenum_start_label: "الرقم الأول:",
    pagenum_format_label: "تنسيق الرقم:",
    pagenum_format_digits: "الرقم فقط",
    pagenum_format_page_n: "صفحة {n}",
    pagenum_format_page_n_of_p: "صفحة {n} من {p}",
    pagenum_format_custom: "مخصص",
    pagenum_custom_label: "نص مخصص (استخدم {n} لرقم الصفحة و{p} للمجموع):",
    pagenum_need_custom: "اكتب نص الترقيم المخصص أولاً.",
    pagenum_bad_start: "يجب أن يكون الرقم الأول عددًا صحيحًا.",
    delete_no_pages: "اختر الصفحات المراد حذفها أولاً.",
    delete_all_pages: "حذف كل الصفحات سيترك مستندًا فارغًا.",
    extract_mode_label: "الإخراج:",
    extract_mode_one: "ملف واحد بكل الصفحات المحددة",
    extract_mode_per_page: "ملف لكل صفحة",
    extract_no_pages: "اختر الصفحات المراد استخراجها أولاً.",
    blank_position_label: "إدراج الصفحات الفارغة:",
    blank_pos_start: "في البداية",
    blank_pos_before: "قبل الصفحة:",
    blank_pos_after: "بعد الصفحة:",
    blank_pos_end: "في النهاية",
    blank_count_label: "عدد الصفحات الفارغة:",
    blank_size_label: "حجم الصفحة الفارغة:",
    blank_size_neighbour: "نفس حجم الصفحة المجاورة",
    blank_bad_page: "يجب أن يكون رقم الصفحة عددًا صحيحًا من 1 إلى الصفحة الأخيرة.",
    blank_bad_count: "يجب أن يكون عدد الصفحات الفارغة عددًا صحيحًا من 1 إلى 1000.",
    mix_step_label: "عدد الصفحات المأخوذة من كل ملف في كل دور:",
    mix_exhausted_label: "عندما تنفد صفحات أحد الملفات:",
    mix_continue: "المتابعة بالملفات المتبقية",
    mix_stop: "التوقف (ترك الصفحات المتبقية)",
    mix_bad_step: "يجب أن يكون عدد الصفحات في كل دور عددًا صحيحًا من 1 إلى 10000.",
    crop_top_label: "الهامش العلوي (مم):",
    crop_bottom_label: "الهامش السفلي (مم):",
    crop_left_label: "الهامش الأيسر (مم):",
    crop_right_label: "الهامش الأيمن (مم):",
    crop_same_note: "يُطبَّق نفس القص على كل صفحة محددة.",
    crop_bad_margin: "يجب أن تكون الهوامش أرقامًا 0 أو أكبر.",
    header_label: "نص الترويسة:",
    footer_label: "نص التذييل:",
    header_pos_label: "موضع الترويسة:",
    footer_pos_label: "موضع التذييل:",
    header_footer_margin_label: "الهامش من الحافة (مم):",
    header_footer_different_first: "صفحة أولى مختلفة (بدون ترويسة أو تذييل في الصفحة 1)",
    header_footer_need_text: "اكتب نص ترويسة أو تذييل أولاً.",
    header_footer_bad_margin: "يجب أن يكون الهامش رقمًا 0 أو أكبر.",
    bad_color: "هذا اللون ليس لونًا بصيغة #RRGGBB.",
    office_engine_heading: "محرك Office ‏(LibreOffice)‏",
    office_engine_ready: "LibreOffice جاهز ({}).",
    office_engine_missing: "LibreOffice غير مثبت بعد. أدوات Office تحتاجه.",
    office_download_size: "حجم التنزيل: {}",
    office_download_button: "تنزيل LibreOffice",
    office_download_retry: "حاول التنزيل مرة أخرى",
    office_downloading: "جارٍ تنزيل LibreOffice… {}",
    office_download_done: "تم تنزيل LibreOffice. جارٍ التثبيت…",
    office_download_failed: "فشل التنزيل: {}",
    office_install_note: "يحتاج المثبت إلى إذن المسؤول على Windows.",
    office_update_check: "التحقق من وجود تحديثات",
    office_update_available: "يتوفر إصدار أحدث من LibreOffice: {}.",
    office_update_latest: "لديك أحدث إصدار مثبت ({}).",
    office_licence_note: "LibreOffice برنامج حر (MPL-2.0 / LGPLv3+). التراخيص: الإعدادات > حول.",
    office_ocr_label: "تعرف على النص أولاً (OCR)",
    excel_layout_label: "التخطيط:",
    excel_layout_one: "ورقة واحدة",
    excel_layout_multiple: "ورقة لكل صفحة",
    office_not_ready: "ثبت LibreOffice أولاً — أدوات Office غير متاحة حتى ذلك الحين.",
    pdfa_level_label: "مستوى PDF/A:",
    pdfa_allow_downgrade: "السماح بمستوى أقل إذا تعذر المستوى المختار",
    html_source_label: "المصدر:",
    html_source_url: "عنوان ويب (URL)",
    html_source_file: "ملف HTML",
    html_source_paste: "HTML ملصوق",
    html_url_label: "عنوان الويب:",
    html_paste_label: "كود HTML:",
    html_fetch_button: "تحميل هذه الصفحة",
    html_page_size_label: "حجم الورق:",
    html_orientation_label: "الاتجاه:",
    html_orientation_portrait: "عمودي",
    html_orientation_landscape: "أفقي",
    html_margin_label: "الهوامش:",
    html_margin_none: "بدون هوامش",
    html_margin_small: "صغيرة (10 مم)",
    html_margin_big: "كبيرة (25 مم)",
    html_single_long: "صفحة طويلة واحدة (بدون فواصل صفحات)",
    html_need_input: "أدخل عنوان ويب أو اختر ملف HTML أو الصق HTML أولاً.",
    html_bad_url: "تعذّر تحميل عنوان الويب: {}",
    redact_search_label: "النص المراد حجبه",
    redact_match_case: "مطابقة حالة الأحرف",
    redact_find_phone: "البحث عن أرقام الهواتف أيضاً",
    redact_find_email: "البحث عن عناوين البريد الإلكتروني أيضاً",
    redact_whole_page: "حجب صفحات كاملة",
    redact_rect_heading: "ارسم مستطيلاً لحجبه",
    redact_add_rect: "إضافة مستطيل",
    redact_preview_button: "معاينة النتائج",
    redact_preview_empty: "لا توجد نتائج بعد — اضغط معاينة النتائج للبحث في الملف.",
    compare_mode_label: "وضع العرض",
    compare_side_by_side: "جنباً إلى جنب",
    compare_overlay: "تراكب المحتوى",
    compare_sensitivity: "الحساسية",
    repair_no_options_note: "الإصلاح بلا خيارات — يستعيد ما يمكن من الملف التالف.",
    scan_note: "تأتي عمليات المسح هنا من ملفات صور — الماسحة الضوئية (WIA/TWAIN) غير متصلة في هذا الإصدار.",
    edit_add_heading: "إضافة إلى الصفحة",
    edit_kind_label: "ما الذي تريد إضافته",
    edit_text_label: "النص المراد إضافته",
    edit_add_item: "إضافة",
    edit_clear_all: "مسح كل المحتوى المضاف",
    edit_form_heading: "تعبئة حقول النموذج",
    edit_detect_fields: "اكتشاف حقول النموذج",
    sign_kind_label: "نوع التوقيع",
    sign_type: "كتابة",
    sign_draw: "رسم",
    sign_upload: "رفع صورة",
    sign_name_label: "اسمك",
    sign_font_label: "خط اليد",
    sign_color_label: "لون التوقيع",
    sign_fields_heading: "حقول",
    sign_add_field: "إضافة حقل",
    sign_clear_pad: "مسح الرسم",
    sign_note: "توقيع مرئي فقط — ليس توقيعاً رقمياً مشفراً.",
    edit_note: "التحرير يضيف المحتوى فقط — لا يتم تغيير النص الأصلي أبداً.",
    pos_page: "صفحة",
    pos_x: "الموضع X (مم)",
    pos_y: "الموضع Y (مم)",
    pos_w: "العرض (مم)",
    pos_h: "الارتفاع (مم)",
    edit_font_label: "الخط",
    edit_size_label: "الحجم (pt)",
    edit_color_label: "اللون",
    redact_need_work: "اكتب نصاً لحجبه، أو فعّل البحث عن الهواتف/البريد الإلكتروني، أو أضف مستطيلاً، أو احجب صفحات كاملة.",
    edit_need_work: "أضف نصاً أو صورة أو شكلاً أو رسماً أولاً — أو املأ حقل نموذج.",
    sign_need_work: "اكتب توقيعاً أو ارسمه أو ارفع صورة له أولاً — أو أضف حقلاً.",
    digisign_cert_label: "الشهادة (.pfx / .p12 / .pem):",
    digisign_choose_cert: "اختر الشهادة…",
    digisign_password_label: "كلمة مرور الشهادة:",
    digisign_reason_label: "السبب (اختياري):",
    digisign_location_label: "الموقع (اختياري):",
    digisign_visible_label: "أضف علامة توقيع مرئية على الصفحة",
    digisign_note: "التوقيع الرقمي (X.509): يوقع التطبيق بشهادتك — ولا ينشئ شهادة نيابة عنك أبداً. لا تُحفظ كلمة مرورك.",
    digisign_invite_heading: "دعوة الآخرين للتوقيع (ملف طلب محلي)",
    digisign_invite_emails_label: "البريد الإلكتروني للمدعوين (مفصول بفواصل):",
    digisign_invite_message_label: "الرسالة (اختيارية):",
    digisign_invite_note: "هذا التطبيق دون اتصال: يُعدّ ملف طلب توقيع تشاركه بنفسك. لا يرسل الدعوات ولا يتتبع الردود.",
    validate_note: "يفحص التوقيعات الرقمية في الملف ويكتب تقريراً. لا يُفحص الإلغاء (دون اتصال).",
    redact_metadata_label: "أزل أيضاً بيانات المستند الوصفية (العنوان، المؤلف، …)",
    sign_drag_heading: "اسحب التوقيع على المعاينة",
    sign_drag_note: "اسحب المربع لنقل التوقيع؛ وستتحدث حقول X/Y.",
    edit_kind_image: "صورة",
    edit_kind_rect: "مستطيل",
    edit_kind_ellipse: "قطع ناقص",
    edit_kind_line: "خط",
    edit_kind_arrow: "سهم",
    edit_kind_freehand: "رسم حر",
    edit_kind_highlight: "تمييز",
    edit_kind_whiteout: "تغطية بيضاء",
    sign_field_fullname: "الاسم الكامل",
    sign_field_initials: "الأحرف الأولى",
    sign_field_date: "التاريخ",
    sign_field_text: "نص مخصص",
};

const APP_DE: AppStrings = AppStrings {
    job_still_running: "Es läuft noch ein Auftrag — brechen Sie ihn ab, bevor Sie diese Seite verlassen.",
    tool_not_built_m9: "{} ist noch nicht gebaut — es kommt mit M9.",
    done_files: "Fertig — {} Dateien sind unten bereit.",
    done_one: "Fertig — Ihre Datei ist unten bereit.",
    cancelled_notice: "Abgebrochen — es wurde nichts geändert. Bereit für einen neuen Versuch.",
    save_copy_as: "Eine Kopie wurde als „{}“ gespeichert.",
    save_copy_failed: "Dort konnte keine Kopie gespeichert werden.",
    cannot_use_here: "„{}“ kann hier nicht verwendet werden — dieses Werkzeug akzeptiert {}.",
    dropped_pdfs_notice: "Abgelegte PDF-Dateien wurden zum Zusammenführen hinzugefügt. (Die Dateityp-Übersicht aus ui-spec §7.3 ist noch nicht gebaut.)",
    palette_hint: "Tippen Sie, was Sie tun möchten… (Esc zum Schließen)",
    no_tool_matches: "Kein Werkzeug passt zu „{}“.",
    did_you_mean: "Meinten Sie:",
    browse_all_tools: "Alle Werkzeuge durchsuchen",
    status_home: "{} Werkzeuge · Offline — Dateien bleiben auf diesem Computer",
    ready: "Bereit",
    recent_files_heading: "Letzte Dateien",
    could_not_open_file: "Die Datei konnte nicht mit der Standard-App geöffnet werden.",
    could_not_open_folder: "Der Ordner konnte nicht geöffnet werden.",
    rotate_auto: "Automatisch drehen (jede Seite erkennen)",
    rotate_manual: "Manuell drehen",
    rotate_cw90: "90° im Uhrzeigersinn",
    rotate_ccw90: "90° gegen den Uhrzeigersinn",
    rotate_180: "180°",
    resolution_label: "Auflösung:",
    dpi_suffix: " dpi",
    jpeg_quality_label: "JPEG-Qualität:",
    percent_suffix: "%",
    new_password: "Neues Passwort:",
    confirm_password: "Passwort bestätigen:",
    passwords_do_not_match: "Die beiden Passwörter stimmen nicht überein.",
    permissions_password: "Berechtigungspasswort (optional):",
    current_password_if_protected: "Aktuelles Passwort (falls die Datei bereits geschützt ist):",
    aes256_recommended: "AES-256 (empfohlen)",
    aes128: "AES-128",
    current_password: "Aktuelles Passwort:",
    tesseract_not_installed: "Tesseract ist nicht installiert, daher kann OCR auf diesem Computer nicht ausgeführt werden.",
    document_languages: "Dokumentensprachen:",
    output_heading: "Ausgabe",
    output_folder_heading: "Ausgabeordner:",
    choose_folder: "Ordner wählen…",
    try_again: "Erneut versuchen",
    rotation_results_heading: "Drehergebnisse:",
    col_page: "Seite",
    col_file: "Datei",
    col_final_angle: "Endwinkel",
    col_confidence: "Konfidenz",
    col_method: "Methode",
    method_text_vote: "text-vote",
    method_osd: "osd",
    method_osd_retry: "osd-retry",
    method_osd_majority: "osd-Mehrheit",
    method_unchanged: "unverändert",
    method_failed: "fehlgeschlagen",
    tesseract_missing: "Tesseract fehlt, daher kann die automatische Drehung die Seitenausrichtung nicht erkennen. Die App enthält Tesseract — installieren Sie die App neu, um es wiederherzustellen, oder installieren Sie Tesseract und fügen Sie es zu PATH hinzu.",
    pages_heading: "Seiten",
    page_thumb_label: "Seite {}",
    choose_tool_heading: "Was möchten Sie mit \"{}\" tun?",
    choose_tool_sub: "Wählen Sie ein Werkzeug — Ihre Datei wird dorthin übernommen.",
    settings_heading: "Einstellungen",
    settings_language: "Sprache",
    settings_output_folder: "Standard-Ausgabeordner",
    settings_output_folder_default: "Gleicher Ordner wie die Eingabedatei",
    settings_use_input_folder: "Ordner der Eingabedatei verwenden",
    settings_update_channel: "Update-Kanal",
    settings_channel_stable: "Stabil",
    settings_channel_beta: "Beta",
    settings_theme: "Design",
    settings_theme_dark: "Dunkel",
    settings_theme_light: "Hell",
    settings_clear_recents: "Letzte Dateien löschen",
    settings_recents_cleared: "Letzte Dateien gelöscht.",
    settings_reset: "Einstellungen zurücksetzen",
    settings_tesseract: "Texterkennungs-Engine (Tesseract)",
    settings_tesseract_found: "Gefunden: {}",
    settings_tesseract_missing: "Nicht gefunden — Automatische Drehung und OCR brauchen sie. Installieren Sie die App neu, um sie wiederherzustellen.",
    thumbs_rendered: "Seitenminiaturen: {} von {} Seiten, gerendert über pdf-core (PDFium).",
    thumbs_unavailable: "Seitenminiaturen nicht verfügbar: {}.",
    rotate_auto_expl: "Scannt zuerst jede Seite, um ihren Winkel zu finden, und dreht dann alle Seiten in einem Speichervorgang.",
    split_mode_ranges: "Nach Seitenbereichen",
    split_mode_fixed: "Alle N Seiten",
    split_mode_every: "Jede Seite einzeln",
    split_mode_max_size: "Nach maximaler Dateigröße",
    split_range_label: "Seitenbereich (z. B. 1-3, 5):",
    split_range_add: "Bereich hinzufügen",
    split_merge_ranges: "Alle Bereiche in eine Datei zusammenführen",
    split_fixed_label: "Seiten pro Datei:",
    split_max_size_label: "Maximale Dateigröße:",
    split_compress: "Jede Ausgabedatei komprimieren",
    split_no_ranges: "Geben Sie mindestens einen Seitenbereich ein.",
    split_unselected: "Seiten in keiner Ausgabe: {}",
    split_invalid_fixed: "Seiten pro Datei müssen eine ganze Zahl ab 1 sein.",
    split_invalid_max_size: "Die maximale Dateigröße muss eine Zahl über 0 sein.",
    organize_editor_heading: "Seiteneditor",
    organize_editor_expl: "Ziehen Sie eine Seite, um sie zu verschieben. Klicken Sie die Nummer einer Seite an, um sie auszuwählen, und fügen Sie danach eine leere Seite ein.",
    organize_insert_blank: "Leere Seite einfügen",
    organize_undo: "Rückgängig",
    organize_reset: "Zurücksetzen",
    organize_rotate: "Drehen",
    organize_duplicate: "Duplizieren",
    organize_delete: "Löschen",
    organize_blank_label: "Leer",
    organize_all_deleted: "Alle Seiten wurden gelöscht — fügen Sie Seiten wieder hinzu oder setzen Sie zurück, um auszuführen.",
    compress_mode_quality: "Qualitätsstufe",
    compress_mode_target: "Zielgröße",
    compress_high: "Hoch (beste Qualität)",
    compress_medium: "Mittel",
    compress_low: "Niedrig (kleinste Datei)",
    compress_custom: "Benutzerdefiniert",
    compress_quality_label: "Qualität:",
    compress_dpi_label: "Maximale Bildauflösung:",
    compress_remove_unused: "Unbenutzte Objekte entfernen",
    compress_keep_metadata: "Dokumentmetadaten behalten",
    compress_keep_attachments: "Eingebettete Dateien behalten",
    compress_target_label: "Zieldateigröße:",
    merge_sort_az: "A–Z sortieren",
    merge_pages_heading: "Seiten und Drehung pro Datei:",
    merge_pages_hint: "Leer bedeutet alle Seiten (z. B. 1-3, 5).",
    rotate_pages_label: "Seiten (z. B. 1-3, 5; leer = alle):",
    rotate_scope_label: "Anwenden auf:",
    rotate_scope_all: "Alle Seiten",
    rotate_scope_portrait: "Nur Hochformatseiten",
    rotate_scope_landscape: "Nur Querformatseiten",
    rotate_per_page: "Pro Seite (Winkel jeder Seite festlegen)",
    rotate_set_all: "Alle Seiten auf den obigen Winkel setzen",
    rotate_set_portrait: "Hochformatseiten auf den obigen Winkel",
    rotate_set_landscape: "Querformatseiten auf den obigen Winkel",
    images_page_size_label: "Seitengröße:",
    images_size_fit: "An Bild anpassen",
    images_size_a4: "A4",
    images_size_letter: "US Letter",
    images_orientation_label: "Ausrichtung:",
    images_portrait: "Hochformat",
    images_landscape: "Querformat",
    images_margin_label: "Ränder:",
    images_margin_none: "Keine Ränder",
    images_margin_small: "Klein",
    images_margin_big: "Groß",
    images_fit_label: "Bildanpassung:",
    images_fit_fit: "Einpassen (ganzes Bild sichtbar)",
    images_fit_fill: "Füllen (deckt die Seite ab)",
    images_rotation_heading: "Drehung pro Datei:",
    pdf_images_mode_label: "Modus:",
    pdf_images_mode_render: "Seiten als Bilder rendern",
    pdf_images_mode_extract: "Eingebettete Bilder extrahieren",
    pdf_images_quality_preset_label: "Qualitätsvoreinstellung:",
    pdf_images_quality_normal: "Normal",
    pdf_images_quality_recommended: "Empfohlen",
    pdf_images_quality_high: "Hoch",
    protect_restrictions_heading: "Erlaubte Aktionen:",
    protect_allow_print: "Drucken erlauben",
    protect_allow_modify: "Ändern erlauben",
    protect_allow_copy: "Kopieren von Text und Bildern erlauben",
    protect_allow_annotate: "Kommentare und Anmerkungen erlauben",
    protect_allow_fill: "Ausfüllen von Formularen erlauben",
    protect_allow_accessibility: "Textextraktion für Barrierefreiheit erlauben",
    protect_allow_assemble: "Zusammenstellen erlauben (Seiten einfügen, drehen, löschen)",
    font_label: "Schriftart:",
    font_size_label: "Schriftgröße:",
    size_small: "Klein",
    size_medium: "Mittel",
    size_large: "Groß",
    text_color_label: "Textfarbe:",
    bg_color_label: "Hintergrundfarbe:",
    bg_none: "Kein Hintergrund",
    text_shadow: "Textschatten",
    opacity_label: "Deckkraft:",
    pos_top: "Oben",
    pos_bottom: "Unten",
    pos_left: "Links",
    pos_center: "Mitte",
    pos_right: "Rechts",
    pages_optional_label: "Seiten (leer = alle Seiten):",
    pages_required_label: "Seiten (zum Beispiel 1-3, 5):",
    watermark_kind_label: "Art des Wasserzeichens:",
    watermark_kind_text: "Text-Wasserzeichen",
    watermark_kind_image: "Bild-Wasserzeichen",
    watermark_text_label: "Wasserzeichen-Text:",
    watermark_image_label: "Wasserzeichen-Bild:",
    watermark_choose_image: "Bild wählen…",
    watermark_no_image: "Noch kein Bild gewählt.",
    watermark_transparency_label: "Transparenz:",
    watermark_transparency_none: "Keine Transparenz",
    watermark_transparency_custom: "Benutzerdefiniert",
    watermark_position_label: "Platzierung:",
    watermark_position_mosaic: "Mosaik (über die Seite wiederholen)",
    watermark_rotation_label: "Drehung:",
    watermark_layer_label: "Ebene:",
    watermark_layer_over: "Über dem Seiteninhalt",
    watermark_layer_under: "Unter dem Seiteninhalt",
    watermark_scope_all: "Alle Seiten",
    watermark_scope_pages: "Seitenbereich:",
    watermark_scope_first: "Nur die erste Seite",
    watermark_scope_all_but_first: "Alle Seiten außer der ersten",
    watermark_need_text: "Geben Sie zuerst den Wasserzeichen-Text ein.",
    watermark_need_image: "Wählen Sie zuerst ein Wasserzeichen-Bild.",
    pagenum_mode_label: "Seiten:",
    pagenum_single: "Einzelseite",
    pagenum_facing: "Doppelseiten",
    pagenum_cover: "Erste Seite ist ein Deckblatt (nicht nummerieren)",
    pagenum_margin_label: "Rand:",
    pagenum_margin_small: "Klein",
    pagenum_margin_recommended: "Empfohlen",
    pagenum_margin_big: "Groß",
    pagenum_start_label: "Erste Nummer:",
    pagenum_format_label: "Zahlenformat:",
    pagenum_format_digits: "Nur die Nummer",
    pagenum_format_page_n: "Seite {n}",
    pagenum_format_page_n_of_p: "Seite {n} von {p}",
    pagenum_format_custom: "Benutzerdefiniert",
    pagenum_custom_label: "Eigener Text ({n} für die Seitenzahl, {p} für die Gesamtzahl):",
    pagenum_need_custom: "Geben Sie zuerst den eigenen Nummerierungstext ein.",
    pagenum_bad_start: "Die erste Nummer muss eine ganze Zahl sein.",
    delete_no_pages: "Wählen Sie zuerst die zu löschenden Seiten.",
    delete_all_pages: "Das Löschen aller Seiten würde ein leeres Dokument hinterlassen.",
    extract_mode_label: "Ausgabe:",
    extract_mode_one: "Eine Datei mit allen ausgewählten Seiten",
    extract_mode_per_page: "Eine Datei pro Seite",
    extract_no_pages: "Wählen Sie zuerst die zu extrahierenden Seiten.",
    blank_position_label: "Leere Seiten einfügen:",
    blank_pos_start: "Am Anfang",
    blank_pos_before: "Vor Seite:",
    blank_pos_after: "Nach Seite:",
    blank_pos_end: "Am Ende",
    blank_count_label: "Anzahl der leeren Seiten:",
    blank_size_label: "Größe der leeren Seite:",
    blank_size_neighbour: "Gleiche Größe wie die Nachbarseite",
    blank_bad_page: "Die Seitenzahl muss eine ganze Zahl von 1 bis zur letzten Seite sein.",
    blank_bad_count: "Die Anzahl der leeren Seiten muss eine ganze Zahl von 1 bis 1000 sein.",
    mix_step_label: "Seiten, die abwechselnd aus jeder Datei genommen werden:",
    mix_exhausted_label: "Wenn eine Datei keine Seiten mehr hat:",
    mix_continue: "Mit den übrigen Dateien fortfahren",
    mix_stop: "Stoppen (die übrigen Seiten auslassen)",
    mix_bad_step: "Die Seitenzahl pro Durchgang muss eine ganze Zahl von 1 bis 10000 sein.",
    crop_top_label: "Oberer Rand (mm):",
    crop_bottom_label: "Unterer Rand (mm):",
    crop_left_label: "Linker Rand (mm):",
    crop_right_label: "Rechter Rand (mm):",
    crop_same_note: "Derselbe Zuschnitt gilt für jede ausgewählte Seite.",
    crop_bad_margin: "Die Ränder müssen Zahlen ab 0 sein.",
    header_label: "Kopfzeilentext:",
    footer_label: "Fußzeilentext:",
    header_pos_label: "Position der Kopfzeile:",
    footer_pos_label: "Position der Fußzeile:",
    header_footer_margin_label: "Abstand vom Rand (mm):",
    header_footer_different_first: "Andere erste Seite (keine Kopf- oder Fußzeile auf Seite 1)",
    header_footer_need_text: "Geben Sie zuerst einen Kopf- oder Fußzeilentext ein.",
    header_footer_bad_margin: "Der Abstand muss eine Zahl ab 0 sein.",
    bad_color: "Diese Farbe ist keine #RRGGBB-Farbe.",
    office_engine_heading: "Office-Engine (LibreOffice)",
    office_engine_ready: "LibreOffice ist bereit ({}).",
    office_engine_missing: "LibreOffice ist noch nicht installiert. Office-Werkzeuge brauchen es.",
    office_download_size: "Downloadgröße: {}",
    office_download_button: "LibreOffice herunterladen",
    office_download_retry: "Erneut versuchen",
    office_downloading: "LibreOffice wird heruntergeladen… {}",
    office_download_done: "LibreOffice heruntergeladen. Installation läuft…",
    office_download_failed: "Der Download ist fehlgeschlagen: {}",
    office_install_note: "Das Installationsprogramm braucht unter Windows Administratorrechte.",
    office_update_check: "Auf Updates prüfen",
    office_update_available: "Eine neuere LibreOffice-Version ist verfügbar: {}.",
    office_update_latest: "Sie haben die neueste angepinnte Version ({}).",
    office_licence_note: "LibreOffice ist freie Software (MPL-2.0 / LGPLv3+). Lizenzen: Einstellungen > Über.",
    office_ocr_label: "Text zuerst erkennen (OCR)",
    excel_layout_label: "Anordnung:",
    excel_layout_one: "Ein Blatt",
    excel_layout_multiple: "Ein Blatt pro Seite",
    office_not_ready: "Installieren Sie zuerst LibreOffice — Office-Werkzeuge sind bis dahin nicht verfügbar.",
    pdfa_level_label: "PDF/A-Stufe:",
    pdfa_allow_downgrade: "Niedrigere Stufe zulassen, falls die gewählte nicht möglich ist",
    html_source_label: "Quelle:",
    html_source_url: "Webadresse (URL)",
    html_source_file: "HTML-Datei",
    html_source_paste: "Eingefügtes HTML",
    html_url_label: "Webadresse:",
    html_paste_label: "HTML-Code:",
    html_fetch_button: "Diese Seite laden",
    html_page_size_label: "Papierformat:",
    html_orientation_label: "Ausrichtung:",
    html_orientation_portrait: "Hochformat",
    html_orientation_landscape: "Querformat",
    html_margin_label: "Ränder:",
    html_margin_none: "Keine Ränder",
    html_margin_small: "Klein (10 mm)",
    html_margin_big: "Groß (25 mm)",
    html_single_long: "Eine lange Seite (ohne Seitenumbrüche)",
    html_need_input: "Geben Sie zuerst eine Webadresse ein, wählen Sie eine HTML-Datei oder fügen Sie HTML ein.",
    html_bad_url: "Diese Webadresse konnte nicht geladen werden: {}",
    redact_search_label: "Zu schwärzender Text",
    redact_match_case: "Groß-/Kleinschreibung beachten",
    redact_find_phone: "Auch Telefonnummern finden",
    redact_find_email: "Auch E-Mail-Adressen finden",
    redact_whole_page: "Ganze Seiten schwärzen",
    redact_rect_heading: "Rechteck zum Schwärzen zeichnen",
    redact_add_rect: "Rechteck hinzufügen",
    redact_preview_button: "Treffer in der Vorschau anzeigen",
    redact_preview_empty: "Noch keine Treffer — klicken Sie auf „Treffer in der Vorschau anzeigen“, um die Datei zu durchsuchen.",
    compare_mode_label: "Ansichtsmodus",
    compare_side_by_side: "Nebeneinander",
    compare_overlay: "Inhaltsüberlagerung",
    compare_sensitivity: "Empfindlichkeit",
    repair_no_options_note: "Die Reparatur hat keine Optionen — sie stellt wieder her, was aus der beschädigten Datei möglich ist.",
    scan_note: "Scans stammen hier aus Bilddateien — ein Hardware-Scanner (WIA/TWAIN) ist in dieser Version nicht angebunden.",
    edit_add_heading: "Zur Seite hinzufügen",
    edit_kind_label: "Was hinzugefügt wird",
    edit_text_label: "Einzufügender Text",
    edit_add_item: "Hinzufügen",
    edit_clear_all: "Alle hinzugefügten Inhalte entfernen",
    edit_form_heading: "Formularfelder ausfüllen",
    edit_detect_fields: "Formularfelder erkennen",
    sign_kind_label: "Signaturtyp",
    sign_type: "Tippen",
    sign_draw: "Zeichnen",
    sign_upload: "Bild hochladen",
    sign_name_label: "Ihr Name",
    sign_font_label: "Handschrift-Schriftart",
    sign_color_label: "Signaturfarbe",
    sign_fields_heading: "Felder",
    sign_add_field: "Feld hinzufügen",
    sign_clear_pad: "Zeichnung löschen",
    sign_note: "Nur eine sichtbare Unterschrift — keine kryptografische digitale Signatur.",
    edit_note: "Bearbeiten fügt nur Inhalte hinzu — der Originaltext wird nie geändert.",
    pos_page: "Seite",
    pos_x: "X-Position (mm)",
    pos_y: "Y-Position (mm)",
    pos_w: "Breite (mm)",
    pos_h: "Höhe (mm)",
    edit_font_label: "Schriftart",
    edit_size_label: "Größe (pt)",
    edit_color_label: "Farbe",
    redact_need_work: "Geben Sie zu schwärzenden Text ein, schalten Sie die Telefon-/E-Mail-Suche ein, fügen Sie ein Rechteck hinzu oder schwärzen Sie ganze Seiten.",
    edit_need_work: "Fügen Sie zuerst Text, ein Bild, eine Form oder eine Zeichnung hinzu — oder füllen Sie ein Formularfeld aus.",
    sign_need_work: "Geben Sie zuerst eine Unterschrift ein, zeichnen Sie eine oder laden Sie ein Bild hoch — oder fügen Sie ein Feld hinzu.",
    digisign_cert_label: "Zertifikat (.pfx / .p12 / .pem):",
    digisign_choose_cert: "Zertifikat wählen…",
    digisign_password_label: "Zertifikatpasswort:",
    digisign_reason_label: "Grund (optional):",
    digisign_location_label: "Ort (optional):",
    digisign_visible_label: "Sichtbare Signaturmarkierung auf der Seite hinzufügen",
    digisign_note: "Digitale Signatur (X.509): Die App signiert mit Ihrem Zertifikat — sie erstellt keines für Sie. Ihr Passwort wird nie gespeichert.",
    digisign_invite_heading: "Andere zum Signieren einladen (lokale Anfragedatei)",
    digisign_invite_emails_label: "E-Mails der Eingeladenen (durch Kommas getrennt):",
    digisign_invite_message_label: "Nachricht (optional):",
    digisign_invite_note: "Diese App ist offline: Sie erstellt eine Signaturanfragedatei, die Sie selbst teilen. Sie sendet keine Einladungen und verfolgt keine Antworten.",
    validate_note: "Prüft die digitalen Signaturen in der Datei und schreibt einen Bericht. Sperrung wird nicht geprüft (offline).",
    redact_metadata_label: "Auch Dokument-Metadaten entfernen (Titel, Autor, …)",
    sign_drag_heading: "Signatur auf der Vorschau ziehen",
    sign_drag_note: "Ziehen Sie das Feld, um die Signatur zu verschieben; die X/Y-Felder werden aktualisiert.",
    edit_kind_image: "Bild",
    edit_kind_rect: "Rechteck",
    edit_kind_ellipse: "Ellipse",
    edit_kind_line: "Linie",
    edit_kind_arrow: "Pfeil",
    edit_kind_freehand: "Freihand",
    edit_kind_highlight: "Hervorhebung",
    edit_kind_whiteout: "Weiß abdecken",
    sign_field_fullname: "Vollständiger Name",
    sign_field_initials: "Initialen",
    sign_field_date: "Datum",
    sign_field_text: "Freitext",
};

/// The app string table for a language.
pub fn app_strings(lang: Language) -> &'static AppStrings {
    match lang {
        Language::English => &APP_EN,
        Language::Arabic => &APP_AR,
        Language::German => &APP_DE,
    }
}

/// `map_error`-style template helpers for the app strings (one
/// function per template so callers never touch the raw `{}`s).
pub fn tool_not_built_m9(lang: Language, tool_name: &str) -> String {
    fill(app_strings(lang).tool_not_built_m9, &[tool_name])
}

/// "Done — …" result notice: one file vs several.
pub fn done_notice(lang: Language, n: usize) -> String {
    if n == 1 {
        app_strings(lang).done_one.to_string()
    } else {
        let n = n.to_string();
        fill(app_strings(lang).done_files, &[&n])
    }
}

pub fn save_copy_as(lang: Language, name: &str) -> String {
    fill(app_strings(lang).save_copy_as, &[name])
}

/// M15: all-pages thumbnail status — `done` of `total` pages
/// rendered through pdf-core (PDFium). The status names the real
/// path, as the old first-page status did (kittest_flow asserts
/// "PDFium" is in it).
pub fn thumbs_rendered(lang: Language, done: usize, total: usize) -> String {
    let done = done.to_string();
    let total = total.to_string();
    fill(app_strings(lang).thumbs_rendered, &[&done, &total])
}

pub fn thumbs_unavailable(lang: Language, detail: &str) -> String {
    fill(app_strings(lang).thumbs_unavailable, &[detail])
}

/// M15: caption under one page thumbnail ("Page 3").
pub fn page_thumb_label(lang: Language, page: u32) -> String {
    let page = page.to_string();
    fill(app_strings(lang).page_thumb_label, &[&page])
}

/// M17: the Split "pages not in any output" warning, with the page
/// list filled in (e.g. "4, 6").
pub fn split_unselected(lang: Language, pages: &str) -> String {
    fill(app_strings(lang).split_unselected, &[pages])
}

/// M15: Home tool-chooser heading for the picked file.
pub fn choose_tool_heading(lang: Language, name: &str) -> String {
    fill(app_strings(lang).choose_tool_heading, &[name])
}

/// M15: settings Tesseract status line ("Found: <path>").
pub fn settings_tesseract_found(lang: Language, path: &str) -> String {
    fill(app_strings(lang).settings_tesseract_found, &[path])
}

pub fn cannot_use_here(lang: Language, name: &str, accepted: &str) -> String {
    fill(app_strings(lang).cannot_use_here, &[name, accepted])
}

pub fn no_tool_matches(lang: Language, query: &str) -> String {
    fill(app_strings(lang).no_tool_matches, &[query])
}

pub fn status_home(lang: Language, tool_count: usize) -> String {
    let n = tool_count.to_string();
    fill(app_strings(lang).status_home, &[&n])
}

/// One page the Auto-Rotate note must name explicitly (boss order
/// 2026-12-17 14:50: the note names every skipped page with its
/// reason, and every page rotated by the majority fallback).
/// `file` is `Some(name)` only for a multi-file batch, where a bare
/// page number would be ambiguous.
#[derive(Debug, Clone, PartialEq)]
pub enum RotationNoteEntry {
    /// Left unchanged: OSD answered but stayed below the confidence
    /// threshold even after the 300 dpi retry.
    SkippedLowConfidence {
        file: Option<String>,
        page: u32,
        guessed_angle: u16,
        confidence: f32,
    },
    /// Left unchanged: no method could determine the orientation
    /// (OSD refusal or a tied text vote).
    SkippedUndetermined { file: Option<String>, page: u32 },
    /// Left unchanged: detection failed for this page.
    Failed { file: Option<String>, page: u32 },
    /// Rotated to the file's confident majority angle although its
    /// own OSD confidence stayed below the threshold.
    Majority {
        file: Option<String>,
        page: u32,
        angle: u16,
        confidence: f32,
    },
}

/// The Auto-Rotate detail note appended to "Done" (M11c A4, extended
/// by boss order 2026-12-17 14:50): one sentence per entry naming
/// the page — skipped pages with the reason (low confidence with
/// the guessed angle and the confidence value, undetermined, or
/// failed) and majority-rotated pages as such. The old note only
/// gave counts ("3 of 8 pages left unchanged"), which hid WHICH
/// pages were still sideways. The leading space separates it from
/// the "Done …" sentence it follows. Empty entries give an empty
/// string (no note at all).
pub fn rotation_detail_note(lang: Language, entries: &[RotationNoteEntry]) -> String {
    if entries.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for entry in entries {
        out.push(' ');
        out.push_str(&rotation_note_sentence(lang, entry));
    }
    match lang {
        Language::English => out.push_str(" See the table below."),
        Language::Arabic => out.push_str(" انظر الجدول أدناه."),
        Language::German => out.push_str(" Siehe Tabelle unten."),
    }
    out
}

fn rotation_note_sentence(lang: Language, entry: &RotationNoteEntry) -> String {
    // "Page 8" / "file.pdf page 8" (batch), per language.
    let subject = |file: &Option<String>, page: u32| match (lang, file) {
        (Language::English, None) => format!("Page {page}"),
        (Language::English, Some(name)) => format!("{name} page {page}"),
        (Language::Arabic, None) => format!("الصفحة {page}"),
        (Language::Arabic, Some(name)) => format!("{name} الصفحة {page}"),
        (Language::German, None) => format!("Seite {page}"),
        (Language::German, Some(name)) => format!("{name} Seite {page}"),
    };
    match entry {
        RotationNoteEntry::SkippedLowConfidence {
            file,
            page,
            guessed_angle,
            confidence,
        } => match lang {
            Language::English => format!(
                "{} was left unchanged — orientation confidence too low (best guess {guessed_angle}°, confidence {confidence:.2}, below {:.2}).",
                subject(file, *page),
                pdf_core::OSD_CONFIDENCE_THRESHOLD
            ),
            Language::Arabic => format!(
                "{} بقيت دون تغيير — ثقة الاتجاه منخفضة جداً (أفضل تخمين {guessed_angle}°، الثقة {confidence:.2}، أقل من {:.2}).",
                subject(file, *page),
                pdf_core::OSD_CONFIDENCE_THRESHOLD
            ),
            Language::German => format!(
                "{} blieb unverändert — Konfidenz der Ausrichtung zu niedrig (beste Schätzung {guessed_angle}°, Konfidenz {confidence:.2}, unter {:.2}).",
                subject(file, *page),
                pdf_core::OSD_CONFIDENCE_THRESHOLD
            ),
        },
        RotationNoteEntry::SkippedUndetermined { file, page } => match lang {
            Language::English => format!(
                "{} was left unchanged — its orientation could not be determined.",
                subject(file, *page)
            ),
            Language::Arabic => format!(
                "{} بقيت دون تغيير — تعذّر تحديد اتجاهها.",
                subject(file, *page)
            ),
            Language::German => format!(
                "{} blieb unverändert — ihre Ausrichtung konnte nicht bestimmt werden.",
                subject(file, *page)
            ),
        },
        RotationNoteEntry::Failed { file, page } => match lang {
            Language::English => format!(
                "{} was left unchanged — detection failed for this page.",
                subject(file, *page)
            ),
            Language::Arabic => format!(
                "{} بقيت دون تغيير — فشل الكشف لهذه الصفحة.",
                subject(file, *page)
            ),
            Language::German => format!(
                "{} blieb unverändert — die Erkennung ist für diese Seite fehlgeschlagen.",
                subject(file, *page)
            ),
        },
        RotationNoteEntry::Majority {
            file,
            page,
            angle,
            confidence,
        } => match lang {
            Language::English => format!(
                "{} was rotated to {angle}° by majority vote of the other pages (its own confidence was {confidence:.2}).",
                subject(file, *page)
            ),
            Language::Arabic => format!(
                "{} دُوّرت إلى {angle}° بأغلبية الصفحات الأخرى (ثقتها الخاصة كانت {confidence:.2}).",
                subject(file, *page)
            ),
            Language::German => format!(
                "{} wurde per Mehrheitsentscheid der anderen Seiten auf {angle}° gedreht (eigene Konfidenz {confidence:.2}).",
                subject(file, *page)
            ),
        },
    }
}

/// "Only N file(s) allowed here — remove a file to add another.",
/// as ONE sentence per language.
pub fn only_n_files(lang: Language, max: usize) -> String {
    match lang {
        Language::English => format!(
            "Only {max} file{} allowed here — remove a file to add another.",
            if max == 1 { "" } else { "s" }
        ),
        Language::Arabic => match max {
            1 => "يُسمح بملف واحد فقط هنا — أزل ملفاً لإضافة آخر.".to_string(),
            2 => "يُسمح بملفين فقط هنا — أزل ملفاً لإضافة آخر.".to_string(),
            _ => format!("يُسمح بـ {max} ملفات فقط هنا — أزل ملفاً لإضافة آخر."),
        },
        Language::German => {
            if max == 1 {
                "Nur 1 Datei ist hier erlaubt — entfernen Sie eine Datei, um eine weitere hinzuzufügen."
                    .to_string()
            } else {
                format!(
                    "Nur {max} Dateien sind hier erlaubt — entfernen Sie eine Datei, um eine weitere hinzuzufügen."
                )
            }
        }
    }
}

/// Status-bar middle on a tool page: localised tool name + file
/// count, as ONE sentence per language.
pub fn status_tool(lang: Language, tool_name: &str, n: usize) -> String {
    match lang {
        Language::English => format!(
            "{tool_name} · {n} file{} added",
            if n == 1 { "" } else { "s" }
        ),
        Language::Arabic => format!("{tool_name} · الملفات المضافة: {n}"),
        Language::German => format!(
            "{tool_name} · {n} Datei{} hinzugefügt",
            if n == 1 { "" } else { "en" }
        ),
    }
}

/// Result-panel line: output name, size, and page count, as ONE
/// sentence per language. `pages` is `None` when the count is
/// unknown (the line then ends after the size, as before).
pub fn result_line(lang: Language, name: &str, size: &str, pages: Option<usize>) -> String {
    let base = format!("{name}  —  {size}");
    match pages {
        None => base,
        Some(p) => match lang {
            Language::English => {
                format!("{base}  —  {p} page{}", if p == 1 { "" } else { "s" })
            }
            Language::Arabic => match p {
                1 => format!("{base}  —  صفحة واحدة"),
                2 => format!("{base}  —  صفحتان"),
                3..=10 => format!("{base}  —  {p} صفحات"),
                _ => format!("{base}  —  {p} صفحة"),
            },
            Language::German => {
                if p == 1 {
                    format!("{base}  —  1 Seite")
                } else {
                    format!("{base}  —  {p} Seiten")
                }
            }
        },
    }
}

/// Collapsed-file header of the merged batch table:
/// "{file} (N pages hidden)", as ONE sentence per language.
/// (M11e wrote "pages" for every count, even 1 — the English row
/// now says "1 page hidden", fixed while the string moved into the
/// table.)
pub fn pages_hidden(lang: Language, file_name: &str, n: usize) -> String {
    match lang {
        Language::English => {
            if n == 1 {
                format!("{file_name} (1 page hidden)")
            } else {
                format!("{file_name} ({n} pages hidden)")
            }
        }
        Language::Arabic => match n {
            1 => format!("{file_name} (صفحة واحدة مخفية)"),
            2 => format!("{file_name} (صفحتان مخفيتان)"),
            3..=10 => format!("{file_name} ({n} صفحات مخفية)"),
            _ => format!("{file_name} ({n} صفحة مخفية)"),
        },
        Language::German => {
            if n == 1 {
                format!("{file_name} (1 Seite ausgeblendet)")
            } else {
                format!("{file_name} ({n} Seiten ausgeblendet)")
            }
        }
    }
}

/// Plain-language relative time for a Recent Files row (§4.7):
/// "just now", "5 minutes ago", "3 hours ago", "2 days ago" — in
/// the interface language (M11f). Arabic uses singular / dual /
/// 3–10 / 11+ forms, like the other plural helpers here.
pub fn relative_time_in(lang: Language, unix: u64) -> String {
    let secs = crate::storage::now_unix().saturating_sub(unix);
    if secs < 60 {
        match lang {
            Language::English => "just now".to_string(),
            Language::Arabic => "الآن".to_string(),
            Language::German => "gerade eben".to_string(),
        }
    } else if secs < 3_600 {
        let m = secs / 60;
        match lang {
            Language::English => format!("{} minute{} ago", m, if m == 1 { "" } else { "s" }),
            Language::Arabic => match m {
                1 => "منذ دقيقة واحدة".to_string(),
                2 => "منذ دقيقتين".to_string(),
                3..=10 => format!("منذ {m} دقائق"),
                _ => format!("منذ {m} دقيقة"),
            },
            Language::German => {
                if m == 1 {
                    "vor 1 Minute".to_string()
                } else {
                    format!("vor {m} Minuten")
                }
            }
        }
    } else if secs < 86_400 {
        let h = secs / 3_600;
        match lang {
            Language::English => format!("{} hour{} ago", h, if h == 1 { "" } else { "s" }),
            Language::Arabic => match h {
                1 => "منذ ساعة واحدة".to_string(),
                2 => "منذ ساعتين".to_string(),
                3..=10 => format!("منذ {h} ساعات"),
                _ => format!("منذ {h} ساعة"),
            },
            Language::German => {
                if h == 1 {
                    "vor 1 Stunde".to_string()
                } else {
                    format!("vor {h} Stunden")
                }
            }
        }
    } else {
        let d = secs / 86_400;
        match lang {
            Language::English => format!("{} day{} ago", d, if d == 1 { "" } else { "s" }),
            Language::Arabic => match d {
                1 => "منذ يوم واحد".to_string(),
                2 => "منذ يومين".to_string(),
                3..=10 => format!("منذ {d} أيام"),
                _ => format!("منذ {d} يوم"),
            },
            Language::German => {
                if d == 1 {
                    "vor 1 Tag".to_string()
                } else {
                    format!("vor {d} Tagen")
                }
            }
        }
    }
}

/// One Recent Files row: file name, the tool that produced it, and
/// when it was produced, as ONE sentence per language (arch §6.3).
/// `when` is the already-localised relative time
/// ([`relative_time_in`]); `moved` appends the "file has moved"
/// note. File names and tool names stay untranslated by nature.
/// The "file has moved" note on its own (M12: the mockup Recent
/// Files row shows it as the grey status instead of green "Ready").
pub fn moved_note(lang: Language) -> &'static str {
    match lang {
        Language::English => "file has moved",
        Language::Arabic => "تم نقل الملف",
        Language::German => "Datei wurde verschoben",
    }
}

pub fn recent_file_label(
    lang: Language,
    name: &str,
    tool_name: &str,
    when: &str,
    moved: bool,
) -> String {
    let mut s = format!("{name}  —  {tool_name}  —  {when}");
    if moved {
        s.push_str("  —  ");
        s.push_str(moved_note(lang));
    }
    s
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
        assert_eq!(crate::registry::TOOLS.len(), 49);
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
        // tool_display / run_label now cover all 28 tools.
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

    /// M12 fix: the picker filter label follows the tool's accepted
    /// extensions — image sets get "Image files", Word sets "Word
    /// documents", anything else "Supported files" — translated in
    /// every language, never empty, never the same as "All files".
    #[test]
    fn dialog_filter_labels_for_matches_extensions() {
        let cases: [(&[&str], &str, &str, &str); 4] = [
            (&["pdf"], "PDF files", "ملفات PDF", "PDF-Dateien"),
            (
                &["jpg", "jpeg", "png", "webp", "bmp", "tiff", "heic", "gif"],
                "Image files",
                "ملفات الصور",
                "Bilddateien",
            ),
            (
                &["docx", "doc"],
                "Word documents",
                "مستندات Word",
                "Word-Dokumente",
            ),
            (
                &["xlsx"],
                "Supported files",
                "الملفات المدعومة",
                "Unterstützte Dateien",
            ),
        ];
        for (exts, en, ar, de) in cases {
            for lang in ALL_LANGS {
                let (primary, all) = dialog_filter_labels_for(lang, exts);
                assert!(!primary.trim().is_empty(), "{lang:?}: empty primary label");
                assert!(!all.trim().is_empty(), "{lang:?}: empty All label");
                assert_ne!(primary, all, "{lang:?}: labels must differ");
            }
            assert_eq!(dialog_filter_labels_for(Language::English, exts).0, en);
            assert_eq!(dialog_filter_labels_for(Language::Arabic, exts).0, ar);
            assert_eq!(dialog_filter_labels_for(Language::German, exts).0, de);
        }
        // The T-C2P-04 set (no gif) is an image set too.
        assert_eq!(
            dialog_filter_labels_for(
                Language::English,
                &["jpg", "jpeg", "png", "webp", "bmp", "tiff", "heic"]
            )
            .0,
            "Image files"
        );
    }

    /// M11f: every job message template is present and non-empty in
    /// every language, and the English row is exactly the wording
    /// `job.rs` used before M11f.
    #[test]
    fn job_table_complete() {
        fn fields(t: &JobStrings) -> [(&'static str, &'static str); 98] {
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
                ("svg_needs_one", t.svg_needs_one),
                ("svg_needs_exactly_one", t.svg_needs_exactly_one),
                ("digisign_needs_one", t.digisign_needs_one),
                ("digisign_needs_exactly_one", t.digisign_needs_exactly_one),
                ("digisign_needs_cert", t.digisign_needs_cert),
                ("validate_needs_one", t.validate_needs_one),
                ("validate_needs_exactly_one", t.validate_needs_exactly_one),
                ("svg_note", t.svg_note),
                ("digisign_note", t.digisign_note),
                ("validate_note", t.validate_note),
                ("redact_metadata_note", t.redact_metadata_note),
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
                ("watermark_needs_one", t.watermark_needs_one),
                ("watermark_needs_exactly_one", t.watermark_needs_exactly_one),
                ("pagenumbers_needs_one", t.pagenumbers_needs_one),
                ("pagenumbers_needs_exactly_one", t.pagenumbers_needs_exactly_one),
                ("delete_needs_one", t.delete_needs_one),
                ("delete_needs_exactly_one", t.delete_needs_exactly_one),
                ("extract_needs_one", t.extract_needs_one),
                ("extract_needs_exactly_one", t.extract_needs_exactly_one),
                ("crop_needs_one", t.crop_needs_one),
                ("crop_needs_exactly_one", t.crop_needs_exactly_one),
                ("headerfooter_needs_one", t.headerfooter_needs_one),
                ("headerfooter_needs_exactly_one", t.headerfooter_needs_exactly_one),
                ("blank_bad_position", t.blank_bad_position),
                ("blank_bad_count", t.blank_bad_count),
                ("mix_bad_step", t.mix_bad_step),
                ("image_convert_failed", t.image_convert_failed),
                ("compress_note", t.compress_note),
                ("ocr_none_needed", t.ocr_none_needed),
                ("protect_note", t.protect_note),
                ("unlock_note", t.unlock_note),
                ("pdf_to_word_needs_one", t.pdf_to_word_needs_one),
                (
                    "pdf_to_word_needs_exactly_one",
                    t.pdf_to_word_needs_exactly_one,
                ),
                ("pdf_to_excel_needs_one", t.pdf_to_excel_needs_one),
                (
                    "pdf_to_excel_needs_exactly_one",
                    t.pdf_to_excel_needs_exactly_one,
                ),
                (
                    "pdf_to_powerpoint_needs_one",
                    t.pdf_to_powerpoint_needs_one,
                ),
                (
                    "pdf_to_powerpoint_needs_exactly_one",
                    t.pdf_to_powerpoint_needs_exactly_one,
                ),
                ("word_to_pdf_needs_one", t.word_to_pdf_needs_one),
                (
                    "word_to_pdf_needs_exactly_one",
                    t.word_to_pdf_needs_exactly_one,
                ),
                ("excel_to_pdf_needs_one", t.excel_to_pdf_needs_one),
                (
                    "excel_to_pdf_needs_exactly_one",
                    t.excel_to_pdf_needs_exactly_one,
                ),
                (
                    "powerpoint_to_pdf_needs_one",
                    t.powerpoint_to_pdf_needs_one,
                ),
                (
                    "powerpoint_to_pdf_needs_exactly_one",
                    t.powerpoint_to_pdf_needs_exactly_one,
                ),
                ("pdfa_needs_one", t.pdfa_needs_one),
                ("pdfa_needs_exactly_one", t.pdfa_needs_exactly_one),
                ("html_to_pdf_needs_one", t.html_to_pdf_needs_one),
                (
                    "html_to_pdf_needs_exactly_one",
                    t.html_to_pdf_needs_exactly_one,
                ),
                ("download_failed", t.download_failed),
                ("pdfa_note", t.pdfa_note),
                ("office_note", t.office_note),
            ("redact_needs_one", t.redact_needs_one),
            ("redact_needs_exactly_one", t.redact_needs_exactly_one),
            ("compare_needs_two", t.compare_needs_two),
            ("repair_needs_one", t.repair_needs_one),
            ("repair_needs_exactly_one", t.repair_needs_exactly_one),
            ("edit_needs_one", t.edit_needs_one),
            ("edit_needs_exactly_one", t.edit_needs_exactly_one),
            ("sign_needs_one", t.sign_needs_one),
            ("sign_needs_exactly_one", t.sign_needs_exactly_one),
            ("scan_needs_one", t.scan_needs_one),
            ("redact_note", t.redact_note),
            ("redact_painted_only_note", t.redact_painted_only_note),
            ("compare_note", t.compare_note),
            ("repair_note", t.repair_note),
            ("edit_note", t.edit_note),
            ("sign_note", t.sign_note),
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

    /// M11f (final wiring): every `app.rs` string is present and
    /// non-empty in every language, and the English row is exactly
    /// the wording `app.rs` used before M11f.
    #[test]
    fn app_table_complete() {
        fn fields(t: &AppStrings) -> [(&'static str, &'static str); 344] {
            [
                ("job_still_running", t.job_still_running),
                ("tool_not_built_m9", t.tool_not_built_m9),
                ("done_files", t.done_files),
                ("done_one", t.done_one),
                ("cancelled_notice", t.cancelled_notice),
                ("save_copy_as", t.save_copy_as),
                ("save_copy_failed", t.save_copy_failed),
                ("cannot_use_here", t.cannot_use_here),
                ("dropped_pdfs_notice", t.dropped_pdfs_notice),
                ("palette_hint", t.palette_hint),
                ("no_tool_matches", t.no_tool_matches),
                ("did_you_mean", t.did_you_mean),
                ("browse_all_tools", t.browse_all_tools),
                ("status_home", t.status_home),
                ("ready", t.ready),
                ("recent_files_heading", t.recent_files_heading),
                ("could_not_open_file", t.could_not_open_file),
                ("could_not_open_folder", t.could_not_open_folder),
                ("rotate_auto", t.rotate_auto),
                ("rotate_manual", t.rotate_manual),
                ("rotate_cw90", t.rotate_cw90),
                ("rotate_ccw90", t.rotate_ccw90),
                ("rotate_180", t.rotate_180),
                ("resolution_label", t.resolution_label),
                ("dpi_suffix", t.dpi_suffix),
                ("jpeg_quality_label", t.jpeg_quality_label),
                ("percent_suffix", t.percent_suffix),
                ("new_password", t.new_password),
                ("confirm_password", t.confirm_password),
                ("passwords_do_not_match", t.passwords_do_not_match),
                ("permissions_password", t.permissions_password),
                (
                    "current_password_if_protected",
                    t.current_password_if_protected,
                ),
                ("aes256_recommended", t.aes256_recommended),
                ("aes128", t.aes128),
                ("current_password", t.current_password),
                ("tesseract_not_installed", t.tesseract_not_installed),
                ("document_languages", t.document_languages),
                ("output_heading", t.output_heading),
                ("output_folder_heading", t.output_folder_heading),
                ("choose_folder", t.choose_folder),
                ("try_again", t.try_again),
                ("rotation_results_heading", t.rotation_results_heading),
                ("col_page", t.col_page),
                ("col_file", t.col_file),
                ("col_final_angle", t.col_final_angle),
                ("col_confidence", t.col_confidence),
                ("col_method", t.col_method),
                ("method_text_vote", t.method_text_vote),
                ("method_osd", t.method_osd),
                ("method_osd_retry", t.method_osd_retry),
                ("method_osd_majority", t.method_osd_majority),
                ("method_unchanged", t.method_unchanged),
                ("method_failed", t.method_failed),
                ("tesseract_missing", t.tesseract_missing),
                ("pages_heading", t.pages_heading),
                ("page_thumb_label", t.page_thumb_label),
                ("choose_tool_heading", t.choose_tool_heading),
                ("choose_tool_sub", t.choose_tool_sub),
                ("settings_heading", t.settings_heading),
                ("settings_language", t.settings_language),
                ("settings_output_folder", t.settings_output_folder),
                (
                    "settings_output_folder_default",
                    t.settings_output_folder_default,
                ),
                (
                    "settings_use_input_folder",
                    t.settings_use_input_folder,
                ),
                ("settings_update_channel", t.settings_update_channel),
                ("settings_channel_stable", t.settings_channel_stable),
                ("settings_channel_beta", t.settings_channel_beta),
                ("settings_theme", t.settings_theme),
                ("settings_theme_dark", t.settings_theme_dark),
                ("settings_theme_light", t.settings_theme_light),
                ("settings_clear_recents", t.settings_clear_recents),
                ("settings_recents_cleared", t.settings_recents_cleared),
                ("settings_reset", t.settings_reset),
                ("settings_tesseract", t.settings_tesseract),
                ("settings_tesseract_found", t.settings_tesseract_found),
                ("settings_tesseract_missing", t.settings_tesseract_missing),
                ("thumbs_rendered", t.thumbs_rendered),
                ("thumbs_unavailable", t.thumbs_unavailable),
                ("rotate_auto_expl", t.rotate_auto_expl),
                ("split_mode_ranges", t.split_mode_ranges),
                ("split_mode_fixed", t.split_mode_fixed),
                ("split_mode_every", t.split_mode_every),
                ("split_mode_max_size", t.split_mode_max_size),
                ("split_range_label", t.split_range_label),
                ("split_range_add", t.split_range_add),
                ("split_merge_ranges", t.split_merge_ranges),
                ("split_fixed_label", t.split_fixed_label),
                ("split_max_size_label", t.split_max_size_label),
                ("split_compress", t.split_compress),
                ("split_no_ranges", t.split_no_ranges),
                ("split_unselected", t.split_unselected),
                ("split_invalid_fixed", t.split_invalid_fixed),
                ("split_invalid_max_size", t.split_invalid_max_size),
                ("organize_editor_heading", t.organize_editor_heading),
                ("organize_editor_expl", t.organize_editor_expl),
                ("organize_insert_blank", t.organize_insert_blank),
                ("organize_undo", t.organize_undo),
                ("organize_reset", t.organize_reset),
                ("organize_rotate", t.organize_rotate),
                ("organize_duplicate", t.organize_duplicate),
                ("organize_delete", t.organize_delete),
                ("organize_blank_label", t.organize_blank_label),
                ("organize_all_deleted", t.organize_all_deleted),
                ("compress_mode_quality", t.compress_mode_quality),
                ("compress_mode_target", t.compress_mode_target),
                ("compress_high", t.compress_high),
                ("compress_medium", t.compress_medium),
                ("compress_low", t.compress_low),
                ("compress_custom", t.compress_custom),
                ("compress_quality_label", t.compress_quality_label),
                ("compress_dpi_label", t.compress_dpi_label),
                ("compress_remove_unused", t.compress_remove_unused),
                ("compress_keep_metadata", t.compress_keep_metadata),
                ("compress_keep_attachments", t.compress_keep_attachments),
                ("compress_target_label", t.compress_target_label),
                ("merge_sort_az", t.merge_sort_az),
                ("merge_pages_heading", t.merge_pages_heading),
                ("merge_pages_hint", t.merge_pages_hint),
                ("rotate_pages_label", t.rotate_pages_label),
                ("rotate_scope_label", t.rotate_scope_label),
                ("rotate_scope_all", t.rotate_scope_all),
                ("rotate_scope_portrait", t.rotate_scope_portrait),
                ("rotate_scope_landscape", t.rotate_scope_landscape),
                ("rotate_per_page", t.rotate_per_page),
                ("rotate_set_all", t.rotate_set_all),
                ("rotate_set_portrait", t.rotate_set_portrait),
                ("rotate_set_landscape", t.rotate_set_landscape),
                ("images_page_size_label", t.images_page_size_label),
                ("images_size_fit", t.images_size_fit),
                ("images_size_a4", t.images_size_a4),
                ("images_size_letter", t.images_size_letter),
                ("images_orientation_label", t.images_orientation_label),
                ("images_portrait", t.images_portrait),
                ("images_landscape", t.images_landscape),
                ("images_margin_label", t.images_margin_label),
                ("images_margin_none", t.images_margin_none),
                ("images_margin_small", t.images_margin_small),
                ("images_margin_big", t.images_margin_big),
                ("images_fit_label", t.images_fit_label),
                ("images_fit_fit", t.images_fit_fit),
                ("images_fit_fill", t.images_fit_fill),
                ("images_rotation_heading", t.images_rotation_heading),
                ("pdf_images_mode_label", t.pdf_images_mode_label),
                ("pdf_images_mode_render", t.pdf_images_mode_render),
                ("pdf_images_mode_extract", t.pdf_images_mode_extract),
                ("pdf_images_quality_preset_label", t.pdf_images_quality_preset_label),
                ("pdf_images_quality_normal", t.pdf_images_quality_normal),
                ("pdf_images_quality_recommended", t.pdf_images_quality_recommended),
                ("pdf_images_quality_high", t.pdf_images_quality_high),
                ("protect_restrictions_heading", t.protect_restrictions_heading),
                ("protect_allow_print", t.protect_allow_print),
                ("protect_allow_modify", t.protect_allow_modify),
                ("protect_allow_copy", t.protect_allow_copy),
                ("protect_allow_annotate", t.protect_allow_annotate),
                ("protect_allow_fill", t.protect_allow_fill),
                ("protect_allow_accessibility", t.protect_allow_accessibility),
                ("protect_allow_assemble", t.protect_allow_assemble),
                ("font_label", t.font_label),
                ("font_size_label", t.font_size_label),
                ("size_small", t.size_small),
                ("size_medium", t.size_medium),
                ("size_large", t.size_large),
                ("text_color_label", t.text_color_label),
                ("bg_color_label", t.bg_color_label),
                ("bg_none", t.bg_none),
                ("text_shadow", t.text_shadow),
                ("opacity_label", t.opacity_label),
                ("pos_top", t.pos_top),
                ("pos_bottom", t.pos_bottom),
                ("pos_left", t.pos_left),
                ("pos_center", t.pos_center),
                ("pos_right", t.pos_right),
                ("pages_optional_label", t.pages_optional_label),
                ("pages_required_label", t.pages_required_label),
                ("watermark_kind_label", t.watermark_kind_label),
                ("watermark_kind_text", t.watermark_kind_text),
                ("watermark_kind_image", t.watermark_kind_image),
                ("watermark_text_label", t.watermark_text_label),
                ("watermark_image_label", t.watermark_image_label),
                ("watermark_choose_image", t.watermark_choose_image),
                ("watermark_no_image", t.watermark_no_image),
                ("watermark_transparency_label", t.watermark_transparency_label),
                ("watermark_transparency_none", t.watermark_transparency_none),
                ("watermark_transparency_custom", t.watermark_transparency_custom),
                ("watermark_position_label", t.watermark_position_label),
                ("watermark_position_mosaic", t.watermark_position_mosaic),
                ("watermark_rotation_label", t.watermark_rotation_label),
                ("watermark_layer_label", t.watermark_layer_label),
                ("watermark_layer_over", t.watermark_layer_over),
                ("watermark_layer_under", t.watermark_layer_under),
                ("watermark_scope_all", t.watermark_scope_all),
                ("watermark_scope_pages", t.watermark_scope_pages),
                ("watermark_scope_first", t.watermark_scope_first),
                ("watermark_scope_all_but_first", t.watermark_scope_all_but_first),
                ("watermark_need_text", t.watermark_need_text),
                ("watermark_need_image", t.watermark_need_image),
                ("pagenum_mode_label", t.pagenum_mode_label),
                ("pagenum_single", t.pagenum_single),
                ("pagenum_facing", t.pagenum_facing),
                ("pagenum_cover", t.pagenum_cover),
                ("pagenum_margin_label", t.pagenum_margin_label),
                ("pagenum_margin_small", t.pagenum_margin_small),
                ("pagenum_margin_recommended", t.pagenum_margin_recommended),
                ("pagenum_margin_big", t.pagenum_margin_big),
                ("pagenum_start_label", t.pagenum_start_label),
                ("pagenum_format_label", t.pagenum_format_label),
                ("pagenum_format_digits", t.pagenum_format_digits),
                ("pagenum_format_page_n", t.pagenum_format_page_n),
                ("pagenum_format_page_n_of_p", t.pagenum_format_page_n_of_p),
                ("pagenum_format_custom", t.pagenum_format_custom),
                ("pagenum_custom_label", t.pagenum_custom_label),
                ("pagenum_need_custom", t.pagenum_need_custom),
                ("pagenum_bad_start", t.pagenum_bad_start),
                ("delete_no_pages", t.delete_no_pages),
                ("delete_all_pages", t.delete_all_pages),
                ("extract_mode_label", t.extract_mode_label),
                ("extract_mode_one", t.extract_mode_one),
                ("extract_mode_per_page", t.extract_mode_per_page),
                ("extract_no_pages", t.extract_no_pages),
                ("blank_position_label", t.blank_position_label),
                ("blank_pos_start", t.blank_pos_start),
                ("blank_pos_before", t.blank_pos_before),
                ("blank_pos_after", t.blank_pos_after),
                ("blank_pos_end", t.blank_pos_end),
                ("blank_count_label", t.blank_count_label),
                ("blank_size_label", t.blank_size_label),
                ("blank_size_neighbour", t.blank_size_neighbour),
                ("blank_bad_page", t.blank_bad_page),
                ("blank_bad_count", t.blank_bad_count),
                ("mix_step_label", t.mix_step_label),
                ("mix_exhausted_label", t.mix_exhausted_label),
                ("mix_continue", t.mix_continue),
                ("mix_stop", t.mix_stop),
                ("mix_bad_step", t.mix_bad_step),
                ("crop_top_label", t.crop_top_label),
                ("crop_bottom_label", t.crop_bottom_label),
                ("crop_left_label", t.crop_left_label),
                ("crop_right_label", t.crop_right_label),
                ("crop_same_note", t.crop_same_note),
                ("crop_bad_margin", t.crop_bad_margin),
                ("header_label", t.header_label),
                ("footer_label", t.footer_label),
                ("header_pos_label", t.header_pos_label),
                ("footer_pos_label", t.footer_pos_label),
                ("header_footer_margin_label", t.header_footer_margin_label),
                ("header_footer_different_first", t.header_footer_different_first),
                ("header_footer_need_text", t.header_footer_need_text),
                ("header_footer_bad_margin", t.header_footer_bad_margin),
                ("bad_color", t.bad_color),
                ("office_engine_heading", t.office_engine_heading),
                ("office_engine_ready", t.office_engine_ready),
                ("office_engine_missing", t.office_engine_missing),
                ("office_download_size", t.office_download_size),
                ("office_download_button", t.office_download_button),
                ("office_download_retry", t.office_download_retry),
                ("office_downloading", t.office_downloading),
                ("office_download_done", t.office_download_done),
                ("office_download_failed", t.office_download_failed),
                ("office_install_note", t.office_install_note),
                ("office_update_check", t.office_update_check),
                ("office_update_available", t.office_update_available),
                ("office_update_latest", t.office_update_latest),
                ("office_licence_note", t.office_licence_note),
                ("office_ocr_label", t.office_ocr_label),
                ("excel_layout_label", t.excel_layout_label),
                ("excel_layout_one", t.excel_layout_one),
                ("excel_layout_multiple", t.excel_layout_multiple),
                ("office_not_ready", t.office_not_ready),
                ("pdfa_level_label", t.pdfa_level_label),
                ("pdfa_allow_downgrade", t.pdfa_allow_downgrade),
                ("html_source_label", t.html_source_label),
                ("html_source_url", t.html_source_url),
                ("html_source_file", t.html_source_file),
                ("html_source_paste", t.html_source_paste),
                ("html_url_label", t.html_url_label),
                ("html_paste_label", t.html_paste_label),
                ("html_fetch_button", t.html_fetch_button),
                ("html_page_size_label", t.html_page_size_label),
                ("html_orientation_label", t.html_orientation_label),
                ("html_orientation_portrait", t.html_orientation_portrait),
                ("html_orientation_landscape", t.html_orientation_landscape),
                ("html_margin_label", t.html_margin_label),
                ("html_margin_none", t.html_margin_none),
                ("html_margin_small", t.html_margin_small),
                ("html_margin_big", t.html_margin_big),
                ("html_single_long", t.html_single_long),
                ("html_need_input", t.html_need_input),
                ("html_bad_url", t.html_bad_url),
            ("redact_search_label", t.redact_search_label),
            ("redact_match_case", t.redact_match_case),
            ("redact_find_phone", t.redact_find_phone),
            ("redact_find_email", t.redact_find_email),
            ("redact_whole_page", t.redact_whole_page),
            ("redact_rect_heading", t.redact_rect_heading),
            ("redact_add_rect", t.redact_add_rect),
            ("redact_preview_button", t.redact_preview_button),
            ("redact_preview_empty", t.redact_preview_empty),
            ("compare_mode_label", t.compare_mode_label),
            ("compare_side_by_side", t.compare_side_by_side),
            ("compare_overlay", t.compare_overlay),
            ("compare_sensitivity", t.compare_sensitivity),
            ("repair_no_options_note", t.repair_no_options_note),
            ("scan_note", t.scan_note),
            ("edit_add_heading", t.edit_add_heading),
            ("edit_kind_label", t.edit_kind_label),
            ("edit_text_label", t.edit_text_label),
            ("edit_add_item", t.edit_add_item),
            ("edit_clear_all", t.edit_clear_all),
            ("edit_form_heading", t.edit_form_heading),
            ("edit_detect_fields", t.edit_detect_fields),
            ("sign_kind_label", t.sign_kind_label),
            ("sign_type", t.sign_type),
            ("sign_draw", t.sign_draw),
            ("sign_upload", t.sign_upload),
            ("sign_name_label", t.sign_name_label),
            ("sign_font_label", t.sign_font_label),
            ("sign_color_label", t.sign_color_label),
            ("sign_fields_heading", t.sign_fields_heading),
            ("sign_add_field", t.sign_add_field),
            ("sign_clear_pad", t.sign_clear_pad),
            ("sign_note", t.sign_note),
            ("edit_note", t.edit_note),
            ("pos_page", t.pos_page),
            ("pos_x", t.pos_x),
            ("pos_y", t.pos_y),
            ("pos_w", t.pos_w),
            ("pos_h", t.pos_h),
            ("edit_font_label", t.edit_font_label),
            ("edit_size_label", t.edit_size_label),
            ("edit_color_label", t.edit_color_label),
            ("redact_need_work", t.redact_need_work),
            ("edit_need_work", t.edit_need_work),
            ("sign_need_work", t.sign_need_work),
            ("edit_kind_image", t.edit_kind_image),
            ("edit_kind_rect", t.edit_kind_rect),
            ("edit_kind_ellipse", t.edit_kind_ellipse),
            ("edit_kind_line", t.edit_kind_line),
            ("edit_kind_arrow", t.edit_kind_arrow),
            ("edit_kind_freehand", t.edit_kind_freehand),
            ("edit_kind_highlight", t.edit_kind_highlight),
            ("edit_kind_whiteout", t.edit_kind_whiteout),
            ("sign_field_fullname", t.sign_field_fullname),
            ("sign_field_initials", t.sign_field_initials),
            ("sign_field_date", t.sign_field_date),
            ("sign_field_text", t.sign_field_text),
            ]
        }
        for lang in ALL_LANGS {
            for (field, value) in fields(app_strings(lang)) {
                assert!(
                    !value.trim().is_empty(),
                    "{lang:?}: empty app field {field}"
                );
            }
        }
        // Spot-check the English row against the pre-M11f wording.
        let en = app_strings(Language::English);
        assert_eq!(
            en.job_still_running,
            "A job is still running — cancel it before leaving this page."
        );
        assert_eq!(
            en.tool_not_built_m9,
            "{} is not built yet — it arrives with M9."
        );
        assert_eq!(en.done_files, "Done — {} files are ready below.");
        assert_eq!(en.done_one, "Done — your file is ready below.");
        assert_eq!(
            en.cancelled_notice,
            "Cancelled — nothing was changed. Ready to run again."
        );
        assert_eq!(en.save_copy_as, "Saved a copy as \"{}\".");
        // M15 spot-checks: the new strings' English wording.
        assert_eq!(en.pages_heading, "Pages");
        assert_eq!(en.page_thumb_label, "Page {}");
        assert_eq!(en.settings_heading, "Settings");
        assert_eq!(en.settings_channel_stable, "Stable");
        assert_eq!(en.settings_channel_beta, "Beta");
        // M16 spot-checks: the theme strings' English wording.
        assert_eq!(en.settings_theme, "Theme");
        assert_eq!(en.settings_theme_dark, "Dark");
        assert_eq!(en.settings_theme_light, "Light");
        assert_eq!(
            en.thumbs_rendered,
            "Page thumbnails: {} of {} pages, rendered through pdf-core (PDFium)."
        );
        assert_eq!(
            en.rotate_auto_expl,
            "Scans every page first to find its angle, then rotates all pages in one save."
        );
        // M17 spot-checks: the Split panel + Organize editor strings.
        assert_eq!(en.split_mode_ranges, "By page ranges");
        assert_eq!(en.split_mode_fixed, "Every N pages");
        assert_eq!(en.split_mode_every, "Every page separately");
        assert_eq!(en.split_mode_max_size, "By maximum file size");
        assert_eq!(en.split_range_add, "Add range");
        assert_eq!(en.split_merge_ranges, "Merge all ranges into one file");
        assert_eq!(en.split_compress, "Compress each output file");
        assert_eq!(en.split_unselected, "Pages not in any output: {}");
        assert_eq!(en.organize_editor_heading, "Page editor");
        assert_eq!(en.organize_insert_blank, "Insert blank page");
        assert_eq!(en.organize_undo, "Undo");
        assert_eq!(en.organize_reset, "Reset");
        assert_eq!(en.organize_rotate, "Rotate");
        assert_eq!(en.organize_duplicate, "Duplicate");
        assert_eq!(en.organize_delete, "Delete");
        // M18 spot-checks: the Compress / Rotate / Protect panel strings.
        assert_eq!(en.compress_high, "High (best quality)");
        assert_eq!(en.compress_low, "Low (smallest file)");
        assert_eq!(en.compress_target_label, "Target file size:");
        assert_eq!(en.merge_sort_az, "Sort A–Z");
        assert_eq!(en.rotate_per_page, "Per page (set each page's angle)");
        assert_eq!(en.rotate_scope_portrait, "Portrait pages only");
        assert_eq!(en.images_size_a4, "A4");
        assert_eq!(en.pdf_images_mode_extract, "Extract embedded images");
        assert_eq!(en.protect_allow_print, "Allow printing");
        assert_eq!(en.protect_allow_assemble, "Allow assembling (insert, rotate, delete pages)");

        assert_eq!(
            en.cannot_use_here,
            "\"{}\" cannot be used here — this tool accepts {}."
        );
        assert_eq!(en.palette_hint, "Type what you want to do…  (Esc to close)");
        assert_eq!(
            en.status_home,
            "{} tools · Offline — files stay on this computer"
        );
        assert_eq!(en.rotate_cw90, "90° clockwise");
        assert_eq!(en.aes256_recommended, "AES-256 (recommended)");
        assert_eq!(en.col_final_angle, "Final angle");
        assert_eq!(en.method_text_vote, "text-vote");
        assert_eq!(
            en.tesseract_missing,
            "Tesseract is missing, so Auto-Rotate cannot detect page orientation. The app bundles Tesseract — reinstall the app to restore it, or install Tesseract and add it to your PATH."
        );
        assert_eq!(
            en.tesseract_missing,
            pdf_core::TESSERACT_MISSING_MESSAGE,
            "English tesseract_missing must repeat the pdf-core const verbatim"
        );
        // The Arabic and German rows must actually differ from the
        // English row (a copy-paste of the English text would pass
        // the non-empty check but is not a translation) — except
        // the documented identicals: engine codes (`text-vote`,
        // `osd`, `osd-retry`), the number-only `180°`, the standard name
        // `AES-128`, the unit suffix ` dpi`, and (German only)
        // the `%` suffix.
        let identical_in_all: [&str; 9] = [
            "method_text_vote",
            "method_osd",
            "method_osd_retry",
            "rotate_180",
            "aes128",
            "dpi_suffix",
            "images_size_a4",
            "images_size_letter",
            "edit_kind_ellipse",
        ];
        for lang in [Language::Arabic, Language::German] {
            let other = app_strings(lang);
            for (field, en_value) in fields(en) {
                if identical_in_all.contains(&field) {
                    continue;
                }
                if lang == Language::German && field == "percent_suffix" {
                    continue;
                }
                // "Beta" is the same channel name in German.
                if lang == Language::German && field == "settings_channel_beta" {
                    continue;
                }
                // "Normal" is the same word in German.
                if lang == Language::German && field == "pdf_images_quality_normal" {
                    continue;
                }
                let other_value = fields(other)
                    .into_iter()
                    .find(|(f, _)| *f == field)
                    .unwrap()
                    .1;
                assert_ne!(
                    other_value, en_value,
                    "{lang:?}: app field {field} is still English"
                );
            }
        }
    }

    /// M11f (final wiring): the plural-sensitive app sentences are
    /// whole sentences in every language (singular / plural, plus
    /// Arabic dual).
    #[test]
    fn app_plural_helpers() {
        assert_eq!(
            done_notice(Language::English, 1),
            "Done — your file is ready below."
        );
        assert_eq!(
            done_notice(Language::English, 2),
            "Done — 2 files are ready below."
        );
        assert_eq!(
            done_notice(Language::Arabic, 2),
            "تم — 2 ملفات جاهزة أدناه."
        );
        assert_eq!(
            done_notice(Language::German, 3),
            "Fertig — 3 Dateien sind unten bereit."
        );
        assert_eq!(
            tool_not_built_m9(Language::English, "Split PDF"),
            "Split PDF is not built yet — it arrives with M9."
        );
        // Boss order 2026-12-17 14:50: the note names each skipped /
        // majority page with its reason, in all three languages.
        assert_eq!(rotation_detail_note(Language::English, &[]), "");
        assert_eq!(
            rotation_detail_note(
                Language::English,
                &[RotationNoteEntry::SkippedLowConfidence {
                    file: None,
                    page: 8,
                    guessed_angle: 270,
                    confidence: 0.22,
                }]
            ),
            " Page 8 was left unchanged — orientation confidence too low (best guess 270°, confidence 0.22, below 2.00). See the table below."
        );
        assert_eq!(
            rotation_detail_note(
                Language::English,
                &[
                    RotationNoteEntry::Majority {
                        file: Some("scan.pdf".to_string()),
                        page: 5,
                        angle: 270,
                        confidence: 1.20,
                    },
                    RotationNoteEntry::Failed {
                        file: Some("scan.pdf".to_string()),
                        page: 6,
                    },
                    RotationNoteEntry::SkippedUndetermined {
                        file: None,
                        page: 7,
                    },
                ]
            ),
            " scan.pdf page 5 was rotated to 270° by majority vote of the other pages (its own confidence was 1.20). scan.pdf page 6 was left unchanged — detection failed for this page. Page 7 was left unchanged — its orientation could not be determined. See the table below."
        );
        assert_eq!(
            rotation_detail_note(
                Language::Arabic,
                &[RotationNoteEntry::SkippedLowConfidence {
                    file: None,
                    page: 12,
                    guessed_angle: 270,
                    confidence: 1.63,
                }]
            ),
            " الصفحة 12 بقيت دون تغيير — ثقة الاتجاه منخفضة جداً (أفضل تخمين 270°، الثقة 1.63، أقل من 2.00). انظر الجدول أدناه."
        );
        assert_eq!(
            rotation_detail_note(
                Language::German,
                &[RotationNoteEntry::Majority {
                    file: None,
                    page: 3,
                    angle: 90,
                    confidence: 0.85,
                }]
            ),
            " Seite 3 wurde per Mehrheitsentscheid der anderen Seiten auf 90° gedreht (eigene Konfidenz 0.85). Siehe Tabelle unten."
        );
        assert_eq!(
            only_n_files(Language::English, 1),
            "Only 1 file allowed here — remove a file to add another."
        );
        assert_eq!(
            only_n_files(Language::Arabic, 2),
            "يُسمح بملفين فقط هنا — أزل ملفاً لإضافة آخر."
        );
        assert_eq!(
            only_n_files(Language::German, 2),
            "Nur 2 Dateien sind hier erlaubt — entfernen Sie eine Datei, um eine weitere hinzuzufügen."
        );
        assert_eq!(
            status_tool(Language::English, "Merge PDF", 1),
            "Merge PDF · 1 file added"
        );
        assert_eq!(
            status_tool(Language::English, "Merge PDF", 2),
            "Merge PDF · 2 files added"
        );
        assert_eq!(
            status_tool(Language::Arabic, "دمج PDF", 2),
            "دمج PDF · الملفات المضافة: 2"
        );
        assert_eq!(
            status_tool(Language::German, "PDF-Dateien zusammenführen", 2),
            "PDF-Dateien zusammenführen · 2 Dateien hinzugefügt"
        );
        assert_eq!(
            result_line(Language::English, "out.pdf", "1.2 MB", Some(1)),
            "out.pdf  —  1.2 MB  —  1 page"
        );
        assert_eq!(
            result_line(Language::English, "out.pdf", "1.2 MB", Some(5)),
            "out.pdf  —  1.2 MB  —  5 pages"
        );
        assert_eq!(
            result_line(Language::English, "out.pdf", "1.2 MB", None),
            "out.pdf  —  1.2 MB"
        );
        assert_eq!(
            result_line(Language::Arabic, "out.pdf", "1.2 MB", Some(2)),
            "out.pdf  —  1.2 MB  —  صفحتان"
        );
        assert_eq!(
            result_line(Language::German, "out.pdf", "1.2 MB", Some(3)),
            "out.pdf  —  1.2 MB  —  3 Seiten"
        );
        assert_eq!(
            pages_hidden(Language::English, "a.pdf", 1),
            "a.pdf (1 page hidden)"
        );
        assert_eq!(
            pages_hidden(Language::English, "a.pdf", 4),
            "a.pdf (4 pages hidden)"
        );
        assert_eq!(
            pages_hidden(Language::Arabic, "a.pdf", 2),
            "a.pdf (صفحتان مخفيتان)"
        );
        assert_eq!(
            pages_hidden(Language::German, "a.pdf", 4),
            "a.pdf (4 Seiten ausgeblendet)"
        );
        assert_eq!(
            recent_file_label(Language::English, "a.pdf", "Merge PDF", "just now", false),
            "a.pdf  —  Merge PDF  —  just now"
        );
        assert_eq!(
            recent_file_label(Language::English, "a.pdf", "Merge PDF", "just now", true),
            "a.pdf  —  Merge PDF  —  just now  —  file has moved"
        );
        assert_eq!(
            recent_file_label(Language::Arabic, "a.pdf", "دمج PDF", "الآن", true),
            "a.pdf  —  دمج PDF  —  الآن  —  تم نقل الملف"
        );
        assert_eq!(
            recent_file_label(
                Language::German,
                "a.pdf",
                "PDF-Dateien zusammenführen",
                "gerade eben",
                true
            ),
            "a.pdf  —  PDF-Dateien zusammenführen  —  gerade eben  —  Datei wurde verschoben"
        );
        assert_eq!(
            save_copy_as(Language::German, "x.pdf"),
            "Eine Kopie wurde als „x.pdf“ gespeichert."
        );
        assert_eq!(
            thumbs_rendered(Language::English, 3, 4),
            "Page thumbnails: 3 of 4 pages, rendered through pdf-core (PDFium)."
        );
        assert_eq!(
            page_thumb_label(Language::German, 2),
            "Seite 2"
        );
        assert_eq!(
            choose_tool_heading(Language::English, "scan.pdf"),
            "What do you want to do with \"scan.pdf\"?"
        );
        assert_eq!(
            cannot_use_here(Language::Arabic, "x.txt", "pdf"),
            "لا يمكن استخدام \"x.txt\" هنا — هذه الأداة تقبل pdf."
        );
        assert_eq!(
            no_tool_matches(Language::German, "zzz"),
            "Kein Werkzeug passt zu „zzz“."
        );
        assert_eq!(
            status_home(Language::English, 22),
            "22 tools · Offline — files stay on this computer"
        );
        // Relative time: English wrapper wording kept, Arabic dual
        // and German singular/plural in the localised version.
        let now = crate::storage::now_unix();
        assert_eq!(relative_time_in(Language::English, now), "just now");
        assert_eq!(relative_time_in(Language::Arabic, now), "الآن");
        assert_eq!(relative_time_in(Language::German, now), "gerade eben");
        assert_eq!(
            relative_time_in(Language::English, now - 120),
            "2 minutes ago"
        );
        assert_eq!(relative_time_in(Language::Arabic, now - 120), "منذ دقيقتين");
        assert_eq!(
            relative_time_in(Language::German, now - 3_600),
            "vor 1 Stunde"
        );
        assert_eq!(
            relative_time_in(Language::English, now - 2 * 86_400),
            "2 days ago"
        );
        assert_eq!(
            relative_time_in(Language::Arabic, now - 5 * 86_400),
            "منذ 5 أيام"
        );
    }
}
