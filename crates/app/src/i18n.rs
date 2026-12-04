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

/// Localised display name + one-line for a tool on the tested screens.
///
/// Only the six Most Popular tools are localised in this spike (they are
/// what Home and the Merge page render). Any other tool falls back to
/// the registry's English name/one-line — a spike limitation, not a
/// translation decision (see module docs).
pub fn tool_display(lang: Language, tool_id: &str) -> Option<(&'static str, &'static str)> {
    let table = strings(lang).popular;
    let popular_ids = crate::registry::MOST_POPULAR;
    popular_ids
        .iter()
        .position(|id| *id == tool_id)
        .map(|i| table[i])
}

/// Localised Run-button label for a tool page. Only Merge is localised
/// in this spike; other tools use the registry's English `run_label`.
pub fn run_label(lang: Language, tool_id: &str) -> Option<&'static str> {
    match (lang, tool_id) {
        (Language::Arabic, "T-ORG-01") | (Language::German, "T-ORG-01") => {
            Some(strings(lang).run_merge)
        }
        _ => None,
    }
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
