// Spike B — lopdf 0.47.0 verification (fresh code written for this spike).
// Usage:
//   spike-b-lopdf run            full suite (prints results, writes out/results.txt)
//   spike-b-lopdf probe <path>   load + page count + extract page 1 (hostile-input probe)
//   spike-b-lopdf probe-pw <path> <password>  load_with_password + extract
// Passwords used here are test-only constants for generated fixtures.
use lopdf::encryption::crypt_filters::{
    Aes128CryptFilter, Aes256CryptFilter, CryptFilter,
};
use lopdf::{Dictionary, Document, EncryptionState, EncryptionVersion, Object, ObjectId, Permissions};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Instant;

const USER_PW: &str = "user-pass";
const OWNER_PW: &str = "owner-pass";
const WRONG_PW: &str = "wrong-pass";

static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn log_line(s: &str) {
    println!("{s}");
    LOG.lock().unwrap().push(s.to_string());
}

fn fix(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join(name)
}

fn out(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("out").join(name)
}


// ---------- encryption ----------

#[derive(Clone, Copy, Debug)]
enum Variant {
    V1Rc4_40,
    V2Rc4_40,
    V2Rc4_128,
    V4Aes128,
    V5Aes256,
}

impl Variant {
    fn name(self) -> &'static str {
        match self {
            Variant::V1Rc4_40 => "V1-RC4-40",
            Variant::V2Rc4_40 => "V2-RC4-40",
            Variant::V2Rc4_128 => "V2-RC4-128",
            Variant::V4Aes128 => "V4-AES-128",
            Variant::V5Aes256 => "V5-AES-256-R6",
        }
    }
    fn all() -> [Variant; 5] {
        [
            Variant::V1Rc4_40,
            Variant::V2Rc4_40,
            Variant::V2Rc4_128,
            Variant::V4Aes128,
            Variant::V5Aes256,
        ]
    }
}

/// Fill 32 bytes with non-cryptographic pseudo-random data (V5 file key only
/// needs 32 unpredictable bytes; this is a test harness, not the product).
fn fill_key32(key: &mut [u8; 32]) {
    let mut x = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9e3779b97f4a7c15)
        ^ (std::process::id() as u64).wrapping_mul(0x2545f4914f6cdd1d);
    for b in key.iter_mut() {
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        *b = (x >> 32) as u8;
    }
}

fn build_state(
    doc: &Document,
    v: Variant,
    user: &str,
    owner: &str,
    perms: Permissions,
    key32: &[u8; 32],
) -> Result<EncryptionState, String> {
    let version = match v {
        Variant::V1Rc4_40 => EncryptionVersion::V1 {
            document: doc,
            owner_password: owner,
            user_password: user,
            permissions: perms,
        },
        Variant::V2Rc4_40 => EncryptionVersion::V2 {
            document: doc,
            owner_password: owner,
            user_password: user,
            key_length: 40,
            permissions: perms,
        },
        Variant::V2Rc4_128 => EncryptionVersion::V2 {
            document: doc,
            owner_password: owner,
            user_password: user,
            key_length: 128,
            permissions: perms,
        },
        Variant::V4Aes128 => EncryptionVersion::V4 {
            document: doc,
            encrypt_metadata: true,
            crypt_filters: BTreeMap::from([(
                b"StdCF".to_vec(),
                Arc::new(Aes128CryptFilter) as Arc<dyn CryptFilter>,
            )]),
            stream_filter: b"StdCF".to_vec(),
            string_filter: b"StdCF".to_vec(),
            owner_password: owner,
            user_password: user,
            permissions: perms,
        },
        Variant::V5Aes256 => EncryptionVersion::V5 {
            encrypt_metadata: true,
            crypt_filters: BTreeMap::from([(
                b"StdCF".to_vec(),
                Arc::new(Aes256CryptFilter) as Arc<dyn CryptFilter>,
            )]),
            file_encryption_key: key32,
            stream_filter: b"StdCF".to_vec(),
            string_filter: b"StdCF".to_vec(),
            owner_password: owner,
            user_password: user,
            permissions: perms,
        },
    };
    EncryptionState::try_from(version).map_err(|e| format!("{e:?}"))
}

fn encrypt_file(src: &Path, dst: &Path, v: Variant, perms: Permissions) -> Result<(), String> {
    let mut doc = Document::load(src).map_err(|e| format!("load: {e:?}"))?;
    let mut key32 = [0u8; 32];
    fill_key32(&mut key32);
    let state = build_state(&doc, v, USER_PW, OWNER_PW, perms, &key32)?;
    doc.encrypt(&state).map_err(|e| format!("encrypt: {e:?}"))?;
    doc.save(dst).map_err(|e| format!("save: {e:?}"))?;
    Ok(())
}

/// Read /Encrypt dictionary values. Prefers lopdf's own parse; falls back to a
/// raw byte scan when a plain load fails (e.g. encrypted file refuses load).
fn encrypt_dict_info(path: &Path) -> String {
    if let Ok(doc) = Document::load(path) {
        if let Ok(d) = doc.get_encrypted() {
            let get_i = |k: &[u8]| {
                d.get(k)
                    .and_then(|o| o.as_i64())
                    .map(|n| n.to_string())
                    .unwrap_or_else(|_| "?".into())
            };
            let cfm = d
                .get(b"CF")
                .and_then(|o| o.as_dict())
                .and_then(|cf| cf.get(b"StdCF"))
                .and_then(|o| o.as_dict())
                .and_then(|f| f.get(b"CFM"))
                .and_then(|o| o.as_name())
                .map(|n| String::from_utf8_lossy(n).into_owned())
                .unwrap_or_else(|_| "?".into());
            return format!(
                "V={} R={} Length={} P={} CFM={} is_encrypted={}",
                get_i(b"V"),
                get_i(b"R"),
                get_i(b"Length"),
                get_i(b"P"),
                cfm,
                doc.is_encrypted()
            );
        }
        return format!("plain load ok, no /Encrypt dict; is_encrypted={}", doc.is_encrypted());
    }
    // Raw fallback: scan for the /Encrypt dict entries in the file bytes.
    let bytes = std::fs::read(path).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    let grab = |key: &str| -> String {
        text.find(key)
            .and_then(|i| {
                let rest = &text[i + key.len()..];
                rest.trim_start()
                    .split(|c: char| !(c.is_ascii_digit() || c == '-'))
                    .next()
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| "?".into())
    };
    format!(
        "plain load FAILED; raw scan: /V {} /R {} /Length {} /P {}",
        grab("/V "),
        grab("/R "),
        grab("/Length "),
        grab("/P ")
    )
}

fn text_contains(path: &Path, pw: Option<&str>, needle: &str) -> String {
    let r = match pw {
        Some(p) => Document::load_with_password(path, p),
        None => Document::load(path),
    };
    match r {
        Ok(doc) => {
            let n = doc.get_pages().len() as u32;
            let want: Vec<u32> = (1..=n).collect();
            match doc.extract_text(&want) {
                Ok(t) => format!("pages={} text_contains({needle:?})={}", n, t.contains(needle)),
                Err(e) => format!("load ok, extract_text FAILED: {e:?}"),
            }
        },
        Err(e) => format!("load FAILED: {e:?}"),
    }
}

fn test_encryption() {
    log_line("=== 2. ENCRYPTION (U17) ===");
    let src = fix("spike-b-base-3page.pdf");
    let perms_all = Permissions::all();
    for v in Variant::all() {
        let fname = format!("enc-{}.pdf", v.name().to_lowercase());
        let dst = out(&fname);
        match encrypt_file(&src, &dst, v, perms_all) {
            Ok(()) => {
                let size = std::fs::metadata(&dst).map(|m| m.len()).unwrap_or(0);
                log_line(&format!(
                    "[ENC-WRITE] {}: OK, {} B, {}",
                    v.name(),
                    size,
                    encrypt_dict_info(&dst)
                ));
                log_line(&format!(
                    "  open user-pw: {}",
                    text_contains(&dst, Some(USER_PW), "Spike B page one alpha")
                ));
                log_line(&format!(
                    "  open owner-pw: {}",
                    text_contains(&dst, Some(OWNER_PW), "Spike B page two bravo")
                ));
                log_line(&format!(
                    "  open wrong-pw: {}",
                    text_contains(&dst, Some(WRONG_PW), "Spike B")
                ));
                log_line(&format!(
                    "  open empty-pw: {}",
                    text_contains(&dst, Some(""), "Spike B")
                ));
                log_line(&format!("  open no-pw (plain load): {}", text_contains(&dst, None, "Spike B")));
                // decrypt() after a plain load, wrong then right password
                match Document::load(&dst) {
                    Ok(mut d) => {
                        let w = d.decrypt(WRONG_PW);
                        log_line(&format!("  plain-load + decrypt(wrong): {:?}", w.map_err(|e| format!("{e:?}"))));
                        let r = d.decrypt(USER_PW);
                        match r {
                            Ok(()) => {
                                let t = d.extract_text(&[1, 2, 3]).unwrap_or_default();
                                log_line(&format!(
                                    "  plain-load + decrypt(user): OK; pages={} extract len={} contains alpha={} text_head={:?}",
                                    d.get_pages().len(),
                                    t.len(),
                                    t.contains("Spike B page one alpha"),
                                    t.chars().take(80).collect::<String>()
                                ));
                            }
                            Err(e) => log_line(&format!("  plain-load + decrypt(user): FAILED: {e:?}")),
                        }
                    }
                    Err(e) => log_line(&format!("  plain load failed, cannot test decrypt(): {e:?}")),
                }
                // Unlock flow: load with password, save, re-check encryption state.
                match Document::load_with_password(&dst, USER_PW) {
                    Ok(mut d) => {
                        let up = out(&format!("unlocked-{}.pdf", v.name().to_lowercase()));
                        match d.save(&up) {
                            Ok(_) => {
                                let re = Document::load(&up);
                                log_line(&format!(
                                    "  unlock-save: reloaded is_encrypted={} text={}",
                                    re.as_ref().map(|x| x.is_encrypted()).unwrap_or(false),
                                    re.map(|x| x
                                        .extract_text(&[1])
                                        .map(|t| t.contains("Spike B page one alpha"))
                                        .unwrap_or(false))
                                        .unwrap_or(false)
                                ));
                            }
                            Err(e) => log_line(&format!("  unlock-save FAILED: {e:?}")),
                        }
                    }
                    Err(e) => log_line(&format!("  unlock load FAILED: {e:?}")),
                }
            }
            Err(e) => log_line(&format!("[ENC-WRITE] {}: FAILED: {e}", v.name())),
        }
    }

    // Permissions: no-print / no-copy.
    log_line("--- permissions ---");
    let perms = Permissions::COPYABLE_FOR_ACCESSIBILITY; // no PRINTABLE, no COPYABLE
    let dst = out("enc-perms-noprint-nocopy.pdf");
    match encrypt_file(&src, &dst, Variant::V4Aes128, perms) {
        Ok(()) => {
            log_line(&format!("  V4 no-print/no-copy write OK: {}", encrypt_dict_info(&dst)));
            if let Ok(doc) = Document::load(&dst) {
                if let Ok(d) = doc.get_encrypted() {
                    let p = d.get(b"P").and_then(|o| o.as_i64()).unwrap_or(0);
                    // P is a signed 32-bit value; low bits carry the flags.
                    let bits = p as u32;
                    log_line(&format!(
                        "  /P raw={} (as u32 {:#010x}): PRINTABLE(bit2)={} COPYABLE(bit4)={} MODIFIABLE(bit3)={}",
                        p,
                        bits,
                        bits & (1 << 2) != 0,
                        bits & (1 << 4) != 0,
                        bits & (1 << 3) != 0
                    ));
                }
            }
            // Re-parse after a decrypt+re-encrypt round trip is covered by the
            // unlock-save above; here check the flag survives a plain re-save
            // of the still-encrypted file is NOT attempted (lopdf cannot
            // re-save encrypted docs without decrypting first).
            log_line(&format!(
                "  open user-pw after perms encrypt: {}",
                text_contains(&dst, Some(USER_PW), "Spike B page one alpha")
            ));
        }
        Err(e) => log_line(&format!("  perms encrypt FAILED: {e}")),
    }

    // Empty user password: does lopdf accept it at all?
    log_line("--- empty user password ---");
    {
        let mut doc = Document::load(&src).unwrap();
        let mut key32 = [0u8; 32];
        fill_key32(&mut key32);
        match build_state(&doc, Variant::V4Aes128, "", OWNER_PW, Permissions::all(), &key32) {
            Ok(state) => match doc.encrypt(&state) {
                Ok(()) => {
                    let dst2 = out("enc-empty-userpw.pdf");
                    let _ = doc.save(&dst2);
                    log_line(&format!(
                        "  V4 with empty user password: encrypt OK; open with empty pw: {}",
                        text_contains(&dst2, Some(""), "Spike B page one alpha")
                    ));
                }
                Err(e) => log_line(&format!("  V4 empty user password: encrypt FAILED: {e:?}")),
            },
            Err(e) => log_line(&format!("  V4 empty user password: state build FAILED: {e}")),
        }
    }

    // Double-encrypt must be refused (AlreadyEncrypted): plain-load the
    // encrypted file (no password, objects still encrypted) and encrypt again.
    log_line("--- double encrypt ---");
    {
        let dst3 = out("enc-double.pdf");
        if let Err(e) = encrypt_file(&src, &dst3, Variant::V4Aes128, Permissions::all()) {
            log_line(&format!("  setup encrypt for double-encrypt test FAILED: {e}"));
            return;
        }
        let mut doc = match Document::load(&dst3) {
            Ok(d) => d,
            Err(e) => {
                log_line(&format!("  plain load of encrypted setup file FAILED: {e:?}"));
                return;
            }
        };
        let mut key32 = [0u8; 32];
        fill_key32(&mut key32);
        match build_state(&doc, Variant::V4Aes128, USER_PW, OWNER_PW, Permissions::all(), &key32) {
            Ok(state) => log_line(&format!("  encrypt(plain-loaded encrypted file): {:?}", doc.encrypt(&state).map_err(|e| format!("{e:?}")))),
            Err(e) => log_line(&format!("  state build failed: {e}")),
        }
    }
    // No-/ID input: R2-R4 need /ID, R6 (V5) must not.
    log_line("--- no-/ID input ---");
    {
        let noid = fix("spike-b-no-id-3page.pdf");
        for v in [Variant::V1Rc4_40, Variant::V2Rc4_128, Variant::V4Aes128, Variant::V5Aes256] {
            let dst = out(&format!("enc-noid-{}.pdf", v.name().to_lowercase()));
            match encrypt_file(&noid, &dst, v, Permissions::all()) {
                Ok(()) => log_line(&format!("  no-/ID + {}: encrypt OK", v.name())),
                Err(e) => log_line(&format!("  no-/ID + {}: encrypt FAILED: {}", v.name(), e)),
            }
        }
    }

    // Decrypt on an unprotected file must fail with NotEncrypted.
    {
        let mut doc = Document::load(&src).unwrap();
        log_line(&format!(
            "  decrypt(unprotected file): {:?}",
            doc.decrypt(USER_PW).map_err(|e| format!("{e:?}"))
        ));
    }
}

// ---------- merge / split machinery (own implementation) ----------

fn inherited_attr(doc: &Document, page_id: ObjectId, key: &[u8]) -> Option<Object> {
    let mut current = page_id;
    let mut seen = HashSet::new();
    loop {
        if !seen.insert(current) {
            return None;
        }
        let node = doc.get_dictionary(current).ok()?;
        if let Ok(value) = node.get(key) {
            match doc.dereference(value) {
                Ok((_, Object::Null)) => {}
                Ok(_) => return Some(value.clone()),
                Err(_) => {}
            }
        }
        match node.get(b"Parent") {
            Ok(parent) => match parent.as_reference() {
                Ok(id) => current = id,
                Err(_) => return None,
            },
            Err(_) => return None,
        }
    }
}

fn materialize_page(doc: &mut Document, page_id: ObjectId) {
    let media = inherited_attr(doc, page_id, b"MediaBox");
    let crop = inherited_attr(doc, page_id, b"CropBox");
    let res = inherited_attr(doc, page_id, b"Resources");
    let rot = inherited_attr(doc, page_id, b"Rotate");
    if let Ok(page) = doc.get_dictionary_mut(page_id) {
        if let Some(m) = media {
            page.set(b"MediaBox", m);
        }
        if let Some(c) = crop {
            page.set(b"CropBox", c);
        }
        if let Some(r) = res {
            page.set(b"Resources", r);
        }
        if let Some(r) = rot {
            page.set(b"Rotate", r);
        } else {
            page.set(b"Rotate", Object::Integer(0));
        }
    }
}

/// Assemble a new document from (source document, selected page numbers) parts.
/// Own implementation: renumber each part, keep all its objects, rebuild the
/// page tree with only the selected pages, drop outlines/bookmarks.
fn assemble(parts: Vec<(Document, Vec<u32>)>) -> Result<Document, String> {
    let mut merged = Document::with_version("1.7");
    let mut max_id: u32 = 1;
    let mut all_pages: Vec<ObjectId> = Vec::new();
    let mut first_catalog: Option<(ObjectId, Object)> = None;
    for (mut doc, wanted) in parts {
        let pages = doc.get_pages();
        for n in &wanted {
            if !pages.contains_key(n) {
                return Err(format!("page {n} not found"));
            }
        }
        for pid in doc.get_pages().into_values() {
            materialize_page(&mut doc, pid);
        }
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;
        // Page ids changed under renumbering: re-resolve the wanted pages now.
        let pages_now = doc.get_pages();
        for n in &wanted {
            all_pages.push(pages_now[n]);
        }
        for (id, obj) in doc.objects.into_iter() {
            let t = obj.type_name().unwrap_or(b"");
            match t {
                b"Catalog" => {
                    if first_catalog.is_none() {
                        first_catalog = Some((id, obj));
                    }
                }
                b"Pages" | b"Outlines" | b"Outline" => {}
                _ => {
                    merged.objects.insert(id, obj);
                }
            }
        }
    }
    if first_catalog.is_none() {
        return Err("no catalog found in inputs".into());
    }
    let (catalog_id, catalog_obj) = first_catalog.unwrap();
    // New Pages root. max_id MUST be set before add_object, otherwise the new
    // object can collide with an id already inserted from a source document.
    merged.max_id = merged.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    let pages_id = merged.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Pages".to_vec()));
        d.set(
            b"Kids",
            Object::Array(all_pages.iter().map(|id| Object::Reference(*id)).collect()),
        );
        d.set(b"Count", Object::Integer(all_pages.len() as i64));
        d
    }));
    for pid in &all_pages {
        if let Ok(page) = merged.get_dictionary_mut(*pid) {
            page.set(b"Parent", Object::Reference(pages_id));
        }
    }
    if let Ok(cat) = catalog_obj.as_dict() {
        let mut cat = cat.clone();
        cat.set(b"Pages", Object::Reference(pages_id));
        cat.remove(b"Outlines");
        cat.remove(b"PageMode");
        merged.objects.insert(catalog_id, Object::Dictionary(cat));
    }
    merged.trailer.set(b"Root", Object::Reference(catalog_id));
    merged.max_id = merged.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    Ok(merged)
}

fn page_rotations(doc: &Document) -> Vec<i64> {
    doc.get_pages()
        .values()
        .map(|pid| {
            doc.get_dictionary(*pid)
                .and_then(|d| d.get(b"Rotate"))
                .and_then(|o| o.as_i64())
                .unwrap_or(0)
        })
        .collect()
}

fn test_roundtrips() {
    log_line("=== 3. ROUND-TRIPS (§9.2) ===");
    let base3 = fix("spike-b-base-3page.pdf");
    let base2 = fix("spike-b-base-2page.pdf");

    // Merge 3 + 2 = 5 pages.
    let t0 = Instant::now();
    let d1 = Document::load(&base3).unwrap();
    let d2 = Document::load(&base2).unwrap();
    let mut merged = assemble(vec![(d1, vec![1, 2, 3]), (d2, vec![1, 2])]).unwrap();
    let merged_path = out("merged-5page.pdf");
    merged.save(&merged_path).unwrap();
    let merge_ms = t0.elapsed();
    let msize = std::fs::metadata(&merged_path).unwrap().len();
    let re = Document::load(&merged_path).unwrap();
    let text = re.extract_text(&[1, 2, 3, 4, 5]).unwrap_or_default();
    let needles = ["alpha", "bravo", "charlie", "delta", "echo"];
    let found: Vec<&str> = needles.iter().filter(|n| text.contains(**n)).copied().collect();
    log_line(&format!(
        "[MERGE] 3+2 -> pages={} (expect 5) rotations={:?} text_markers_found={}/5 {:?} size={} B in {:?}",
        re.get_pages().len(),
        page_rotations(&re),
        found.len(),
        found,
        msize,
        merge_ms
    ));

    // Split: pages 2..3 of the merged file.
    let d = Document::load(&merged_path).unwrap();
    let mut split = assemble(vec![(d, vec![2, 3])]).unwrap();
    let split_path = out("split-p2-3.pdf");
    split.save(&split_path).unwrap();
    let re2 = Document::load(&split_path).unwrap();
    let t2 = re2.extract_text(&[1, 2]).unwrap_or_default();
    log_line(&format!(
        "[SPLIT] pages 2..3 -> pages={} (expect 2) text bravo={} charlie={} alpha={} size={} B",
        re2.get_pages().len(),
        t2.contains("bravo"),
        t2.contains("charlie"),
        t2.contains("alpha"),
        std::fs::metadata(&split_path).unwrap().len()
    ));

    // Rotate: set /Rotate 90/180/270 on the 3 pages of a copy.
    let mut rot = Document::load(&base3).unwrap();
    let orig_size = std::fs::metadata(&base3).unwrap().len();
    for (n, angle) in [(1u32, 90i64), (2, 180), (3, 270)] {
        let pid = rot.get_pages()[&n];
        rot.get_dictionary_mut(pid).unwrap().set(b"Rotate", Object::Integer(angle));
    }
    let rot_path = out("rotated-set.pdf");
    rot.save(&rot_path).unwrap();
    let re3 = Document::load(&rot_path).unwrap();
    let t3 = re3.extract_text(&[1, 2, 3]).unwrap_or_default();
    log_line(&format!(
        "[ROTATE] stored rotations={:?} (expect [90, 180, 270]) text alpha={} bravo={} charlie={} size={} B vs orig {} B",
        page_rotations(&re3),
        t3.contains("alpha"),
        t3.contains("bravo"),
        t3.contains("charlie"),
        std::fs::metadata(&rot_path).unwrap().len(),
        orig_size
    ));

    // Rotate the pre-rotated fixture (90/180/270/0) through a merge: values survive?
    let dr = Document::load(fix("spike-b-rotated-4page.pdf")).unwrap();
    log_line(&format!(
        "[ROTATE-FIXTURE] stored rotations on load: {:?} (expect [90, 180, 270, 0])",
        page_rotations(&dr)
    ));

    // Metadata edit.
    let mut md = Document::load(&base3).unwrap();
    let info_id = md.trailer.get(b"Info").and_then(|o| o.as_reference()).unwrap();
    let info = md.get_dictionary_mut(info_id).unwrap();
    info.set(b"Title", Object::string_literal(b"Spike B Edited Title".to_vec()));
    info.set(b"Author", Object::string_literal(b"Spike B Edited Author".to_vec()));
    let md_path = out("metadata-edited.pdf");
    md.save(&md_path).unwrap();
    let meta = Document::load_metadata(&md_path).unwrap();
    log_line(&format!(
        "[METADATA] title={:?} (expect \"Spike B Edited Title\") author={:?} (expect \"Spike B Edited Author\") pages={}",
        meta.title, meta.author, meta.page_count
    ));

    // Bookmarks: add one per page, save, re-parse TOC.
    let mut bm = Document::load(&base3).unwrap();
    let page_ids: Vec<ObjectId> = bm.get_pages().values().copied().collect();
    for (i, pid) in page_ids.iter().enumerate() {
        bm.add_bookmark(
            lopdf::Bookmark::new(format!("Spike B chapter {}", i + 1), [0.0, 0.0, 0.0], 0, *pid),
            None,
        );
    }
    if let Some(outline_id) = bm.build_outline() {
        bm.catalog_mut().unwrap().set(b"Outlines", Object::Reference(outline_id));
    }
    let bm_path = out("bookmarked.pdf");
    bm.save(&bm_path).unwrap();
    let re4 = Document::load(&bm_path).unwrap();
    match re4.get_toc() {
        Ok(toc) => {
            let titles: Vec<String> = toc.toc.iter().map(|e| e.title.clone()).collect();
            let pages: Vec<usize> = toc.toc.iter().map(|e| e.page).collect();
            log_line(&format!(
                "[BOOKMARKS] toc entries={} titles={:?} pages={:?} errors={:?}",
                toc.toc.len(),
                titles,
                pages,
                toc.errors
            ));
        }
        Err(e) => log_line(&format!("[BOOKMARKS] get_toc FAILED: {e:?}")),
    }

    // Determinism: same merge twice.
    let mka = || {
        let a = Document::load(&base3).unwrap();
        let b = Document::load(&base2).unwrap();
        let mut m = assemble(vec![(a, vec![1, 2, 3]), (b, vec![1, 2])]).unwrap();
        let p = out("det-tmp.pdf");
        m.save(&p).unwrap();
        std::fs::read(&p).unwrap()
    };
    let b1 = mka();
    let b2 = mka();
    let same = b1 == b2;
    let mut first_diff = None;
    if !same {
        for (i, (x, y)) in b1.iter().zip(b2.iter()).enumerate() {
            if x != y {
                first_diff = Some(i);
                break;
            }
        }
    }
    std::fs::write(out("det-a.pdf"), &b1).unwrap();
    std::fs::write(out("det-b.pdf"), &b2).unwrap();
    log_line(&format!(
        "[DETERMINISM] merge twice: len {} vs {} identical={} first_diff_byte={:?} contains /ID={} contains CreationDate={}",
        b1.len(),
        b2.len(),
        same,
        first_diff,
        String::from_utf8_lossy(&b1).contains("/ID"),
        String::from_utf8_lossy(&b1).contains("CreationDate")
    ));
}

// ---------- hostile inputs (subprocess-isolated) ----------

fn run_probe(args: &[&str]) -> (i32, String) {
    let exe = std::env::current_exe().unwrap();
    let mut cmd = Command::new("timeout");
    cmd.arg("30").arg(exe);
    for a in args {
        cmd.arg(a);
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    match cmd.output() {
        Ok(o) => {
            let code = o.status.code().unwrap_or(-1);
            let mut s = String::from_utf8_lossy(&o.stdout).trim().to_string();
            let e = String::from_utf8_lossy(&o.stderr).trim().to_string();
            if !e.is_empty() {
                s.push_str(&format!(" | stderr: {}", e.lines().next().unwrap_or("")));
            }
            (code, s)
        }
        Err(e) => (-99, format!("spawn failed: {e}")),
    }
}

fn test_hostile() {
    log_line("=== 4. HOSTILE INPUTS (typed error, never panic) ===");
    let cases: Vec<(&str, Vec<String>)> = vec![
        ("truncated (55% cut, no xref/trailer)", vec!["probe".into(), fix("spike-b-truncated.pdf").to_string_lossy().into()]),
        ("zero-page (Count 0)", vec!["probe".into(), fix("spike-b-zero-page.pdf").to_string_lossy().into()]),
        ("nested-2000 (deep arrays in catalog)", vec!["probe".into(), fix("spike-b-nested-2000.pdf").to_string_lossy().into()]),
        ("nested-20000 (deep arrays in catalog)", vec!["probe".into(), fix("spike-b-nested-20000.pdf").to_string_lossy().into()]),
        ("broken-xref (object-1 offset corrupted)", vec!["probe".into(), fix("spike-b-broken-xref.pdf").to_string_lossy().into()]),
        ("encrypted, no password (plain load + extract)", vec!["probe".into(), out("enc-v4-aes-128.pdf").to_string_lossy().into()]),
        ("encrypted, wrong password", vec!["probe-pw".into(), out("enc-v4-aes-128.pdf").to_string_lossy().into(), WRONG_PW.into()]),
        ("not a PDF at all", vec!["probe".into(), out("not-a-pdf.pdf").to_string_lossy().into()]),
        ("empty file (0 bytes)", vec!["probe".into(), out("empty.pdf").to_string_lossy().into()]),
    ];
    std::fs::write(out("not-a-pdf.pdf"), b"This is plain text, not a PDF file.\n").unwrap();
    std::fs::write(out("empty.pdf"), b"").unwrap();
    for (name, args) in cases {
        let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let (code, out_s) = run_probe(&refs);
        let verdict = match code {
            0 => "clean result (see output)",
            101 => "PANIC (exit 101) — NO-GO FINDING",
            124 => "TIMEOUT/HANG (124) — NO-GO FINDING",
            _ => "non-zero exit (error path)",
        };
        log_line(&format!("[HOSTILE] {name}: exit={code} [{verdict}] :: {out_s}"));
    }
}

// ---------- performance ----------

fn test_perf() {
    log_line("=== 5. PERFORMANCE (~200-page PDF, single run) ===");
    let big = fix("spike-b-big-200page.pdf");
    let base3 = fix("spike-b-base-3page.pdf");
    let bsize = std::fs::metadata(&big).unwrap().len();

    let t0 = Instant::now();
    let a = Document::load(&big).unwrap();
    let b = Document::load(&base3).unwrap();
    let pages_big: Vec<u32> = (1..=200).collect();
    let mut m = assemble(vec![(a, pages_big), (b, vec![1, 2, 3])]).unwrap();
    let mp = out("perf-merged-203.pdf");
    m.save(&mp).unwrap();
    let merge_t = t0.elapsed();
    let msize = std::fs::metadata(&mp).unwrap().len();
    let re = Document::load(&mp).unwrap();
    log_line(&format!(
        "[PERF-MERGE] 200p ({} B) + 3p -> {} pages, {} B, {:?}",
        bsize,
        re.get_pages().len(),
        msize,
        merge_t
    ));

    let t0 = Instant::now();
    let d = Document::load(&big).unwrap();
    let range: Vec<u32> = (50..=150).collect();
    let mut s = assemble(vec![(d, range)]).unwrap();
    let sp = out("perf-split-101.pdf");
    s.save(&sp).unwrap();
    let split_t = t0.elapsed();
    let re = Document::load(&sp).unwrap();
    log_line(&format!(
        "[PERF-SPLIT] pages 50..150 -> {} pages, {} B, {:?}",
        re.get_pages().len(),
        std::fs::metadata(&sp).unwrap().len(),
        split_t
    ));

    let t0 = Instant::now();
    let mut r = Document::load(&big).unwrap();
    for n in 1..=200u32 {
        let pid = r.get_pages()[&n];
        r.get_dictionary_mut(pid).unwrap().set(b"Rotate", Object::Integer(90));
    }
    let rp = out("perf-rotated-200.pdf");
    r.save(&rp).unwrap();
    let rot_t = t0.elapsed();
    let re = Document::load(&rp).unwrap();
    log_line(&format!(
        "[PERF-ROTATE] set /Rotate 90 on 200 pages -> rotations sample {:?} (first 3), {} B, {:?}",
        page_rotations(&re)[..3].to_vec(),
        std::fs::metadata(&rp).unwrap().len(),
        rot_t
    ));
}

fn probe(path: &Path) {
    match Document::load(path) {
        Ok(doc) => {
            let pages = doc.get_pages().len();
            match doc.extract_text(&[1]) {
                Ok(t) => println!("PROBE-OK pages={} encrypted={} p1_text_len={} p1_head={:?}", pages, doc.is_encrypted(), t.len(), t.chars().take(40).collect::<String>()),
                Err(e) => println!("PROBE-LOAD-OK-EXTRACT-ERR pages={} encrypted={} err={e:?} display={e}", pages, doc.is_encrypted()),
            }
        }
        Err(e) => println!("PROBE-LOAD-ERR err={e:?} display={e}"),
    }
}

fn probe_pw(path: &Path, pw: &str) {
    match Document::load_with_password(path, pw) {
        Ok(doc) => {
            let pages = doc.get_pages().len();
            match doc.extract_text(&[1]) {
                Ok(t) => println!("PROBE-PW-OK pages={} p1_text_len={}", pages, t.len()),
                Err(e) => println!("PROBE-PW-LOAD-OK-EXTRACT-ERR pages={} err={e:?} display={e}", pages),
            }
        }
        Err(e) => println!("PROBE-PW-LOAD-ERR err={e:?} display={e}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("probe") => {
            probe(Path::new(&args[2]));
            return;
        }
        Some("probe-pw") => {
            probe_pw(Path::new(&args[2]), &args[3]);
            return;
        }
        Some("debug") => {
            debug_doc(Path::new(&args[2]));
            return;
        }
        _ => {}
    }
    std::fs::create_dir_all(out("")).unwrap();
    let t0 = Instant::now();
    log_line("Spike B — lopdf 0.47.0 verification");
    test_encryption();
    test_roundtrips();
    test_hostile();
    test_perf();
    log_line(&format!("=== DONE in {:?} ===", t0.elapsed()));
    let text = LOG.lock().unwrap().join("\n") + "\n";
    std::fs::write(out("results.txt"), text).unwrap();
}

#[allow(dead_code)]
fn debug_doc(path: &Path) {
    let doc = Document::load(path).unwrap();
    println!("objects={} catalog={:?} trailer_keys={:?}", doc.objects.len(), doc.catalog().map(|c| c.iter().map(|(k, _)| String::from_utf8_lossy(k).into_owned()).collect::<Vec<_>>()).map_err(|e| format!("{e:?}")), doc.trailer.iter().map(|(k, _)| String::from_utf8_lossy(k).into_owned()).collect::<Vec<_>>());
    println!("pages={:?}", doc.get_pages());
    for (n, pid) in doc.get_pages() {
        let content = doc.get_page_content(pid);
        println!("page {} id {:?} content_len={} head={:?}", n, pid, content.len(), String::from_utf8_lossy(&content).chars().take(60).collect::<String>());
        match doc.get_page_fonts(pid) {
            Ok(fonts) => println!("  fonts: {:?}", fonts.keys().map(|k| String::from_utf8_lossy(k).into_owned()).collect::<Vec<_>>()),
            Err(e) => println!("  fonts ERR: {e:?}"),
        }
    }
    match doc.extract_text(&[1, 2, 3, 4, 5]) {
        Ok(t) => println!("extract_text len={} head={:?}", t.len(), t.chars().take(120).collect::<String>()),
        Err(e) => println!("extract_text ERR: {e:?}"),
    }
}
