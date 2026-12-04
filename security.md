PDF All in One 247 Functional Spec v1.0 — 2026-12-04 — Apache-2.0 (spec text)

# Sign & Security — Functional Spec (T-SEC-01 to T-SEC-10)

## Scope

This document specifies the ten tools of the Sign & Security group. Each tool is
specified in the same shape: purpose, inputs, outputs, options with defaults,
numbered behavior rules, edge and error cases, and black-box test vectors. Tool
names are generic functional names; all wording here is freshly written for this
spec and copies no text from any existing application.

Page chrome (header, file step, options panel layout, primary button placement,
result panel, favourites, search) is defined by the standard tool-page pattern
and is not re-specified here. (Note: at the time of writing, `ui-spec.md` did not
yet exist in this spec directory; the pattern followed is the one described in the
research report §3.2 — file step beside an options panel, a sticky verb-labelled
primary button, and an in-place result panel.)

## Cross-cutting security requirements (apply to every tool in this group)

1. **Passwords are never stored.** A password entered by the user is held only in
   memory for the duration of the single run that needs it, and is cleared as
   soon as that run finishes or is cancelled. It is never written to disk, never
   saved in settings, never kept in recent-files data, and never carried over to
   the next run or the next tool.
2. **Passwords are never logged.** No password, password fragment, password
   length, or password hash appears in any log, error message, crash report, or
   diagnostic output.
3. **Passwords are never displayed.** Password entry fields mask input. A
   password the user types to protect a file must be entered twice (enter +
   confirm) and the two entries must match before the run is allowed.
4. **A failed run leaves the input file untouched.** If a tool refuses or fails,
   it produces no output file and does not modify the input file in place.
5. **Output files never inherit the input's protection silently.** A tool that
   produces a new file states, in its result panel, whether the output is
   protected or unprotected. No tool silently drops protection, and no tool
   silently adds protection the user did not ask for.
6. **Signed files are handled with care.** Any tool that changes a file carrying
   a digital signature must tell the user, before running, that the change may
   make the existing signature fail validation afterwards. (Whether a given tool
   refuses signed input outright is specified per tool below; see also the
   UNDETERMINED list.)

## Offline rule and its one exception

The app works offline and files never leave the user's computer. Nine of the ten
tools in this group run fully offline on the local machine. **Timestamp PDF
(T-SEC-10) is the single exception:** adding a trusted RFC 3161 timestamp
inherently requires contacting a trusted timestamp authority over the network.
That tool therefore requires network access to a user-configured timestamp
authority, and when the machine is offline the tool must be unavailable with a
clear explanation. See T-SEC-10 for the full rule. No other tool in this group
may contact the network.

## Phase summary

| Phase | Tools | Count |
|---|---|---|
| Phase 1 — MVP | T-SEC-01 Protect PDF, T-SEC-02 Unlock PDF | 2 |
| Phase 2 | T-SEC-03 Change Permissions, T-SEC-04 Flatten PDF, T-SEC-05 Sanitize PDF, T-SEC-06 Remove Metadata, T-SEC-07 Remove Restrictions | 5 |
| Phase 3 | T-SEC-09 Validate Signature, T-SEC-10 Timestamp PDF | 2 |
| Phase 3 — DEFERRED | T-SEC-08 Digital Signature | 1 |

Total: 10 tools (2 + 5 + 2 + 1).

**T-SEC-08 Digital Signature is marked DEFERRED honestly:** the research report
§7 states that Rust has no good path for digital-signature creation. The tool is
specified here so the intent is recorded, but it is not committed to any phase
until a feasibility spike finds a workable Rust path. It must not be promised in
Phase 1 or Phase 2.

**T-SEC-01 / T-SEC-02 AES verification flag:** the research report §8.1 lists
Protect / Unlock as MVP with the note "lopdf encryption — verify AES support
before committing". Before Phase 1 commits to these two tools, the implementation
team must verify which encryption strengths the chosen Rust PDF library actually
supports, and the options below must be adjusted to match what is verified. No
specific algorithm support is claimed in this spec until that check is done.

---

## T-SEC-01 — Protect PDF

**Phase:** Phase 1 — MVP (subject to the AES-support verification flag above).

### Purpose

Lock a PDF so that it can only be opened by someone who knows the password, and
encrypt its contents so the document cannot be read by opening the raw file.

### Inputs

- One PDF file.
- An open password, entered by the user (entered twice, must match; see the
  cross-cutting rules above — never stored, never logged, never displayed).
- Optionally, a separate permissions password: a second password that controls
  who may change the file's permissions later. If the user does not set one, the
  open password also governs permission changes.

### Outputs

- A new PDF file containing the same pages and content, protected with the
  password and encrypted. The input file is left unchanged.
- The result panel states that the output is password-protected.

### Options and defaults

- **Encryption strength.** The user may choose a strength level. The exact
  levels offered depend on what the AES-support verification check confirms the
  Rust PDF library can produce; the spec requires at least two levels (a
  standard level and a stronger level) if the library supports them. **Default:
  the strongest verified level.**
- **Permissions password.** Off by default (the open password governs
  permissions unless the user sets a separate one).

### Behavior rules

1. The run is disabled until a file is chosen and the two password entries match
   and are non-empty.
2. The output file must not open without the password: opening it in any PDF
   reader must prompt for the password first.
3. The output file's contents must be encrypted, not merely hidden behind a
   prompt in this app.
4. The input file is never overwritten; the output is a new file.
5. If the input file is already password-protected, the tool requires the current
   password first (to open it) and then applies the new password. It never
   stacks a second password on top of an unreadable file.
6. A password that is empty, or a confirmation that does not match, blocks the
   run with a clear explanation and no output file.

### Edge and error cases

- **Empty password / mismatched confirmation:** run refused, no output.
- **Input already protected, current password wrong:** run refused with a clear
  explanation; no output; the wrong password is not recorded anywhere.
- **Input file is damaged or not a PDF:** run refused with a clear explanation.
- **Input file carries a digital signature:** the user is warned before running
  that protecting the file may make the existing signature fail validation
  afterwards.

### Black-box test vectors

1. **Protect an unprotected 3-page PDF with a password.** Open the output in a
   fresh reader session: it must ask for the password, refuse a wrong password,
   and open normally with the correct password.
2. **Wrong-password refusal.** Protect a file, then attempt to open the output
   with an incorrect password: access must be refused and no page content shown.
3. **Mismatched confirmation.** Enter one password and a different confirmation:
   the run must be blocked and no output file created.
4. **Already-protected input, correct current password.** Protect a file that is
   already protected (supplying its current password), using a new password: the
   output must open with the new password and refuse the old one.
5. **Already-protected input, wrong current password.** Supply a wrong current
   password: the run must be refused and no output file created.

---

## T-SEC-02 — Unlock PDF

**Phase:** Phase 1 — MVP (subject to the AES-support verification flag above).

### Purpose

Remove the open password from a PDF so that the document can be opened freely
afterwards, producing an ordinary unprotected copy.

### Inputs

- One password-protected PDF file.
- The current open password, entered by the user (see the cross-cutting rules —
  never stored, never logged, never displayed).

### Outputs

- A new, unprotected PDF file with the same pages and content. The input file
  is left unchanged.
- The result panel states that the output is no longer password-protected.

### Options and defaults

- No output-changing options. The tool has one job: remove the open password.

### Behavior rules

1. The run is disabled until a file is chosen and a password has been entered.
2. The tool opens the input with the supplied password; if the password is
   wrong, the run is refused and no output is produced.
3. The output file must open in any PDF reader without asking for a password.
4. The output file must not retain any encryption from the input.
5. The input file is never overwritten; the output is a new file.
6. Removing the open password does not by itself change the document's content,
   page order, or permissions settings other than removing the password
   requirement.

### Edge and error cases

- **Wrong password:** run refused with a clear explanation; no output file; the
  wrong password is not recorded anywhere.
- **Input file is not protected:** the run is refused with a clear explanation
  that the file has no password to remove (the tool does not silently copy the
  file and call it unlocked).
- **Input file is damaged or not a PDF:** run refused with a clear explanation.
- **Input file carries a digital signature:** the user is warned before running
  that unlocking may make the existing signature fail validation afterwards.

### Black-box test vectors

1. **Unlock with the correct password.** Protect a file, then unlock it with the
   correct password: the output must open in a fresh reader session with no
   password prompt.
2. **Unlock with a wrong password.** Attempt to unlock with an incorrect
   password: the run must be refused, no output file created, and the input file
   unchanged.
3. **Unlock an already-unprotected file.** Run the tool on a PDF that has no
   password: the tool must refuse with a clear explanation rather than produce a
   pointless copy.
4. **Round trip.** Protect a file and then unlock it: the unlocked output must
   contain the same number of pages and the same readable text as the original
   unprotected file.

---

## T-SEC-03 — Change Permissions

**Phase:** Phase 2.

### Purpose

Set what readers are allowed to do with a PDF — whether they may print it, copy
text from it, change it, or fill in its forms — without necessarily requiring a
password to open it.

### Inputs

- One PDF file.
- The chosen permission settings (see Options).
- If the input file is protected by a permissions password, that password,
  entered by the user (never stored, never logged, never displayed).

### Outputs

- A new PDF file with the same pages and content, carrying the new permission
  settings. The input file is left unchanged.
- The result panel lists the permissions that were set.

### Options and defaults

- **Printing.** Allowed or not allowed. Default: allowed.
- **Copying text and images.** Allowed or not allowed. Default: allowed.
- **Changing the document (editing).** Allowed or not allowed. Default: not
  allowed (see UNDETERMINED — the exact default set for editing is not settled
  by the allowed inputs and must be confirmed).
- **Filling in forms.** Allowed or not allowed. Default: allowed.
- **Permissions password.** Optional; when set, only someone with that password
  can change these settings again. Default: no separate permissions password
  (the settings apply without one).

### Behavior rules

1. The run is disabled until a file is chosen.
2. Permission settings restrict what compliant readers allow; the tool must set
   them in the file itself, not only in this app's own viewer.
3. If the input file is protected by a permissions password and the user does
   not supply it (or supplies a wrong one), the run is refused.
4. The input file is never overwritten; the output is a new file.
5. Changing permissions does not add an open password: the output opens freely
   unless the user also protects it (T-SEC-01).
6. If the user sets no restrictions at all (everything allowed), the tool still
   produces a file whose permission settings record that choice, rather than
   silently doing nothing.

### Edge and error cases

- **Wrong permissions password on a protected input:** run refused with a clear
  explanation; no output.
- **Input file carries a digital signature:** the user is warned before running
  that changing permissions may make the existing signature fail validation.
- **Input file is damaged or not a PDF:** run refused with a clear explanation.
- **All restrictions turned off on a file that already had none:** the tool
  reports that nothing changed and still produces the output file (rule 6).

### Black-box test vectors

1. **Forbid printing and copying.** Set printing and copying to not allowed on a
   test file: the output file's permission settings, inspected in a reader, must
   show printing and copying disallowed while the file still opens freely.
2. **Wrong permissions password.** Protect a file's permissions with a password,
   then attempt to change permissions with a wrong password: the run must be
   refused and no output created.
3. **Allow everything.** Set every permission to allowed: the output must open
   freely and permit printing and copying.
4. **Open password is not added.** Run the tool on an unprotected file without
   setting any password: the output must open with no password prompt.

---

## T-SEC-04 — Flatten PDF

**Phase:** Phase 2.

### Purpose

Make the form fields and annotations in a PDF permanent and uneditable, by
burning their visible appearance into the pages themselves, so the document can
no longer be changed by filling in a field or moving an annotation.

### Inputs

- One PDF file, normally one containing fillable form fields, comments,
  highlights, or other annotations.

### Outputs

- A new PDF file that looks the same as the input but whose form fields and
  annotations can no longer be edited, filled in, or moved. The input file is
  left unchanged.
- The result panel reports how many form fields and annotations were flattened
  (or that there were none).

### Options and defaults

- **Flatten form fields.** On by default.
- **Flatten annotations (comments, highlights, stamps).** On by default.
- The user may turn either off; at least one must be on for the run to proceed.

### Behavior rules

1. The run is disabled until a file is chosen and at least one flatten option
   is on.
2. A flattened form field's current value stays visible on the page, exactly as
   it appeared before, but the field itself no longer exists as an editable
   field.
3. A flattened annotation's visible appearance stays on the page, but the
   annotation itself no longer exists as a separate object.
4. Page count, page order, and all other page content are unchanged.
5. The input file is never overwritten; the output is a new file.
6. If the input has no form fields and no annotations, the tool reports that
   there was nothing to flatten and still produces an identical output file
   (it does not refuse a valid file for having nothing to do).

### Edge and error cases

- **No fields or annotations present:** reported clearly; output still produced.
- **Input file is password-protected:** the user must supply the password first
  (never stored, never logged); a wrong password refuses the run.
- **Input file carries a digital signature:** the user is warned before running
  that flattening may make the existing signature fail validation.
- **Input file is damaged or not a PDF:** run refused with a clear explanation.

### Black-box test vectors

1. **Flatten a form with filled values.** Take a PDF with a filled text field:
   the output must show the filled value on the page, and opening the output in
   a form-capable reader must show no editable field there.
2. **Flatten a highlighted page.** Take a PDF with a highlight annotation: the
   output must still show the highlight visually, and the annotation must no
   longer be listed as an annotation.
3. **Nothing to flatten.** Run the tool on a plain PDF with no fields or
   annotations: it must report that there was nothing to flatten and still
   produce an output file.
4. **Flattening does not change page count.** Flatten a 5-page form: the output
   must still have exactly 5 pages in the same order.

---

## T-SEC-05 — Sanitize PDF

**Phase:** Phase 2.

### Purpose

Strip a PDF of active and hidden content that could carry risk or leak
information — embedded scripts, hidden document data, annotations, and embedded
files — leaving a clean document that contains only its visible pages.

### Inputs

- One PDF file.

### Outputs

- A new PDF file containing the same visible pages, with scripts, hidden data,
  annotations, and embedded files removed. The input file is left unchanged.
- The result panel reports what kinds of content were removed (for example,
  scripts found and removed, embedded files removed), or that nothing
  suspicious was found.

### Options and defaults

- **Remove embedded scripts.** On by default.
- **Remove embedded files (attachments).** On by default.
- **Remove annotations.** On by default.
- **Remove hidden document data.** On by default.
- The user may turn individual categories off; at least one category must be on
  for the run to proceed. (The exact boundary between this tool and Remove
  Metadata, T-SEC-06, is not settled by the allowed inputs — see UNDETERMINED.)

### Behavior rules

1. The run is disabled until a file is chosen and at least one removal category
   is on.
2. Removing scripts must remove them entirely, not merely disable them.
3. Visible page content (text, images, layout) is unchanged; only the selected
   hidden or active content is removed.
4. Page count and page order are unchanged.
5. The input file is never overwritten; the output is a new file.
6. The result panel must say what was removed, in plain terms, so the user can
   see the tool did something — or that the file was already clean.

### Edge and error cases

- **File is already clean (nothing to remove):** reported clearly; output still
  produced.
- **Input file is password-protected:** the user must supply the password first
  (never stored, never logged); a wrong password refuses the run.
- **Input file carries a digital signature:** the user is warned before running
  that sanitizing may make the existing signature fail validation.
- **Input file is damaged or not a PDF:** run refused with a clear explanation.

### Black-box test vectors

1. **Strip an embedded script.** Take a PDF containing an embedded script: the
   output must contain no script, while its pages render identically.
2. **Strip an embedded file.** Take a PDF with an attached file: the output must
   contain no embedded file, and the attachment must no longer be listed.
3. **Already-clean file.** Run the tool on a plain PDF with no scripts,
   attachments, or annotations: it must report that nothing was found to remove
   and still produce an output file.
4. **Visible content survives.** Sanitize a multi-page document and compare the
   rendered pages before and after: text and images must be unchanged.

---

## T-SEC-06 — Remove Metadata

**Phase:** Phase 2.

### Purpose

Strip the hidden document properties from a PDF — such as author, title,
creation details, and other descriptive fields — so the file no longer carries
information about who made it or how it was produced.

### Inputs

- One PDF file.

### Outputs

- A new PDF file with the same visible pages, with its document properties
  removed or emptied. The input file is left unchanged.
- The result panel reports which properties were removed (or that the file had
  none).

### Options and defaults

- **Remove all document properties.** On by default (the tool's single mode).
- No per-field selection is offered in this version; the tool removes the whole
  set of descriptive properties at once. (Whether individual fields can be kept
  is not settled by the allowed inputs — see UNDETERMINED.)

### Behavior rules

1. The run is disabled until a file is chosen.
2. All descriptive document properties (author, title, subject, keywords,
   creator, producer, creation and modification dates, and equivalent fields)
   are removed or emptied in the output.
3. Visible page content, page count, and page order are unchanged.
4. The input file is never overwritten; the output is a new file.
5. The tool does not touch the document's visible content, annotations, form
   fields, or embedded files — only its descriptive properties.
6. The result panel lists what was removed so the user can confirm the
   properties are gone.

### Edge and error cases

- **File has no metadata:** reported clearly; output still produced.
- **Input file is password-protected:** the user must supply the password first
  (never stored, never logged); a wrong password refuses the run.
- **Input file carries a digital signature:** the user is warned before running
  that removing metadata may make the existing signature fail validation.
- **Input file is damaged or not a PDF:** run refused with a clear explanation.

### Black-box test vectors

1. **Strip known properties.** Take a PDF whose properties list an author and a
   title: the output's properties must show those fields empty or absent, while
   the pages render identically.
2. **No metadata present.** Run the tool on a PDF with no document properties:
   it must report that there was nothing to remove and still produce an output
   file.
3. **Visible content survives.** Remove metadata from a multi-page document and
   compare the rendered pages before and after: text, images, and layout must
   be unchanged.
4. **Properties are gone, not just hidden.** Inspect the output file's raw
   document properties (not only this app's display): the author and title
   fields must not be present with their old values.

---

## T-SEC-07 — Remove Restrictions

**Phase:** Phase 2.

### Purpose

Drop the password and security limits on a PDF — including limits on a file
that carries a signature — so the document can be opened, printed, copied, and
changed freely afterwards.

### Inputs

- One PDF file that is password-protected or carries permission restrictions.
- If the file has a password, the current password, entered by the user (never
  stored, never logged, never displayed).

### Outputs

- A new, unrestricted PDF file with the same pages and content: no open
  password, no permission limits. The input file is left unchanged.
- The result panel states that the file is now unrestricted.

### Options and defaults

- No output-changing options. The tool removes all restrictions in one run.

### Behavior rules

1. The run is disabled until a file is chosen.
2. If the input has an open password, the user must supply it; a wrong password
   refuses the run and produces no output.
3. The output file must open in any PDF reader without a password prompt, and
   must permit printing, copying, and editing.
4. The input file is never overwritten; the output is a new file.
5. The tool also works on files that carry a digital signature (per the
   inventory note for this tool), but the user is warned before running that
   removing restrictions may make the existing signature fail validation
   afterwards. (Whether the signature itself is preserved or removed in the
   output is not settled by the allowed inputs — see UNDETERMINED.)
6. Removing restrictions does not change the document's content, page order, or
   visible appearance.

### Edge and error cases

- **Wrong password:** run refused with a clear explanation; no output file; the
  wrong password is not recorded anywhere.
- **Input file has no restrictions at all:** the run is refused with a clear
  explanation that there is nothing to remove (the tool does not silently copy
  the file and call it unrestricted). This differs deliberately from T-SEC-02,
  which also refuses an unprotected file — the two tools agree on this point.
- **Input file carries a digital signature:** warning shown before running (rule
  5); the run proceeds only after the user confirms.
- **Input file is damaged or not a PDF:** run refused with a clear explanation.

### Black-box test vectors

1. **Remove an open password.** Protect a file, then remove restrictions with
   the correct password: the output must open with no password prompt.
2. **Wrong password refusal.** Attempt to remove restrictions with an incorrect
   password: the run must be refused and no output file created.
3. **Remove permission limits only.** Take a file that opens freely but forbids
   printing, and remove restrictions: the output must permit printing.
4. **Already-unrestricted file.** Run the tool on a plain PDF with no password
   and no permission limits: the tool must refuse with a clear explanation
   rather than produce a pointless copy.
5. **Signed file warning.** Run the tool on a signed, restricted file: a warning
   about the signature must be shown before the run proceeds.

---

## T-SEC-08 — Digital Signature

**Phase:** Phase 3 — DEFERRED. Not committed to any release until a feasibility
spike finds a workable Rust path for digital-signature creation. The research
report §7 states that Rust has no good path for this; this tool must not be
promised for Phase 1 or Phase 2.

### Purpose

Sign a PDF with the user's X.509 certificate, so that anyone opening the file
later can check that it came from the certificate holder and has not been
changed since it was signed.

### Inputs

- One PDF file.
- The user's certificate, supplied as a certificate file (PKCS#12 or PEM
  format, per the research report §1.2).
- The certificate file's password, if it has one, entered by the user (never
  stored, never logged, never displayed).
- Optionally, a visible signature placement: the page and position where the
  signature's visible mark appears. Default: no visible mark (invisible
  signature), unless the user chooses a placement.

### Outputs

- A new PDF file carrying the digital signature. The input file is left
  unchanged.
- The result panel states that the file was signed, names the certificate's
  subject (the signer), and gives the signing time.

### Options and defaults

- **Visible signature mark.** Off by default (invisible signature). When on,
  the user picks the page and position.
- **Reason and location fields.** Optional free-text fields recorded with the
  signature. Default: empty.
- **Certificate source.** The user picks a certificate file each time; the app
  keeps no copy of the certificate and no copy of its password after the run.

### Behavior rules

1. The run is disabled until a file is chosen and a valid certificate file has
   been supplied.
2. The certificate must be checked before signing: it must be a valid X.509
   certificate, must not be expired, and must be usable for signing. An invalid
   or expired certificate refuses the run with a clear explanation.
3. If the certificate file is password-protected, the user must supply its
   password; a wrong password refuses the run.
4. The signature must cover the document's contents so that a later change to
   the file can be detected by validation (T-SEC-09).
5. Signing must not change the visible pages except for the optional visible
   signature mark.
6. The input file is never overwritten; the output is a new file.
7. The certificate file and its password are never copied, stored, or logged by
   the app.

### Edge and error cases

- **Expired certificate:** run refused with a clear explanation.
- **Wrong certificate password:** run refused with a clear explanation; no
  output.
- **Certificate not usable for signing:** run refused with a clear explanation.
- **Input file already signed:** signing again is allowed (a second signature is
  added), but the user is told before running that the file already carries a
  signature.
- **Input file is password-protected:** the user must supply the document
  password first (never stored, never logged); a wrong password refuses the run.
- **Input file is damaged or not a PDF:** run refused with a clear explanation.

### Black-box test vectors

1. **Sign with a valid certificate, then validate.** Sign a test file with a
   valid test certificate, then check it with T-SEC-09: validation must report
   the signature as valid and name the signer.
2. **Expired certificate refusal.** Attempt to sign with an expired test
   certificate: the run must be refused and no output file created.
3. **Wrong certificate password.** Attempt to sign with a password-protected
   certificate file and a wrong password: the run must be refused and no output
   file created.
4. **Tamper detection.** Sign a file, then change one character of its text in
   the output copy by other means, and validate: validation must report that
   the signature no longer matches the document.
5. **Negative — no certificate supplied.** Attempt to run with a file but no
   certificate: the run must be blocked before any signing is attempted.

---

## T-SEC-09 — Validate Signature

**Phase:** Phase 3.

### Purpose

Check the digital signatures in a PDF and report whether each one is valid, who
signed it, and the details of the certificate that was used — so the user can
decide whether to trust the document.

### Inputs

- One PDF file (normally one carrying one or more digital signatures).

### Outputs

- A validation report, shown in the result panel, listing for each signature:
  whether it is valid or not, the signer's name from the certificate, the
  signing time, and the certificate's key details (issuer, validity dates).
- No new PDF file is produced: this tool inspects the input and reports; it
  does not modify the file. (The input file is left unchanged in all cases.)

### Options and defaults

- No output-changing options. The tool reports what it finds.

### Behavior rules

1. The run is disabled until a file is chosen.
2. For each signature, the tool checks that the document has not changed since
   it was signed, and that the certificate was valid at the signing time.
3. The report distinguishes clearly between "valid", "invalid (document
   changed)", "invalid (certificate problem)", and "no signature found" — it
   never reports a vague pass/fail with no reason.
4. The report names the signer and the signing time for every signature found,
   including invalid ones where that information is still readable.
5. Validation is performed locally against the certificate embedded in the file.
   (Whether revocation status is checked online is not settled by the allowed
   inputs — see UNDETERMINED. If revocation is not checked, the report must say
   so plainly rather than implying a full trust check was done.)
6. The tool never modifies the input file, even when validation fails.

### Edge and error cases

- **No signature in the file:** the report states clearly that the file carries
  no digital signature (this is a completed check, not an error).
- **Document changed after signing:** reported as invalid with the reason that
  the document no longer matches the signature.
- **Expired certificate at signing time:** reported as invalid with the reason
  given.
- **Input file is password-protected:** the user must supply the password first
  (never stored, never logged); a wrong password refuses the run.
- **Input file is damaged or not a PDF:** run refused with a clear explanation.

### Black-box test vectors

1. **Valid signature.** Validate a file signed with a valid test certificate
   (produced by T-SEC-08 or by another trusted tool): the report must say the
   signature is valid and name the signer.
2. **Tampered document.** Validate a signed file whose text was changed after
   signing: the report must say the signature is invalid and give the reason
   that the document changed.
3. **No signature.** Validate a plain unsigned PDF: the report must state
   clearly that the file carries no digital signature.
4. **Expired certificate.** Validate a file signed with a certificate that was
   already expired when it signed: the report must say the signature is invalid
   and give the certificate reason.
5. **Multiple signatures.** Validate a file carrying two signatures, one valid
   and one invalid: the report must list both separately with their own results.

---

## T-SEC-10 — Timestamp PDF

**Phase:** Phase 3.

### Purpose

Add a trusted RFC 3161 timestamp to a PDF, proving that the document existed in
its current form at a particular time, as attested by an independent timestamp
authority.

### Inputs

- One PDF file.
- A timestamp authority chosen and configured by the user (the service's address
  and any credentials it requires). The app ships with no authority
  pre-configured and no default authority.

### Outputs

- A new PDF file carrying the trusted timestamp. The input file is left
  unchanged.
- The result panel states the timestamped time and the authority that issued it.

### Options and defaults

- **Timestamp authority.** No default. The user must configure one before the
  tool can run; the configuration is stored in settings (the authority's
  address only — any credentials are handled under the same never-stored rule as
  passwords unless the user explicitly asks the app to remember them, which is
  not part of this version).
- **Timestamp the document as-is.** The tool timestamps the file the user
  supplies; it does not sign the file first (signing is T-SEC-08's job).

### Behavior rules

1. **This tool requires network access.** Adding a trusted timestamp inherently
   requires contacting a timestamp authority over the network. This is the
   single exception to the app's offline-local rule: the tool sends a hash of
   the document to the configured authority and receives a timestamp token in
   return. The document file itself is not uploaded — only the data the
   timestamp protocol requires.
2. The run is disabled until a file is chosen and a timestamp authority has been
   configured.
3. If the machine is offline, or the configured authority cannot be reached, the
   tool must be unavailable and must explain clearly, in plain terms, that
   timestamping needs an internet connection to the configured timestamp
   authority and cannot be done offline. It must not pretend to timestamp
   locally, and it must not fall back to stamping the local clock time and
   presenting it as a trusted timestamp.
4. If the authority rejects the request, the run fails with a clear explanation
   and no output file is produced.
5. The timestamp token received from the authority is embedded in the output
   file in the standard form, so that other tools can verify it later.
6. The input file is never overwritten; the output is a new file.
7. A timestamp proves when the document existed; it does not by itself prove
   who wrote it. The result panel must not describe the timestamp as a
   signature or as proof of authorship.

### Edge and error cases

- **Offline:** the tool is unavailable with a clear explanation (rule 3); no
  output, no local-clock fallback.
- **No authority configured:** the run is blocked with a clear explanation
  telling the user to configure a timestamp authority first.
- **Authority unreachable or rejects the request:** run fails with a clear
  explanation; no output file.
- **Input file carries a digital signature:** the user is warned before running
  that timestamping may affect how the existing signature validates afterwards.
- **Input file is password-protected:** the user must supply the password first
  (never stored, never logged); a wrong password refuses the run.
- **Input file is damaged or not a PDF:** run refused with a clear explanation.

### Black-box test vectors

1. **Timestamp a file with a reachable test authority.** With a working
   timestamp authority configured, timestamp a test PDF: the output must carry
   a timestamp token whose time matches the authority's response, and the
   result panel must name the authority and the time.
2. **Offline refusal.** With the network disabled, attempt to timestamp a file:
   the tool must be unavailable with a clear explanation that timestamping
   needs an internet connection to the configured authority, and no output file
   must be created. No local-clock timestamp may appear in any output.
3. **No authority configured.** Attempt to run with no timestamp authority
   configured: the run must be blocked with a clear explanation, before any
   network attempt.
4. **Unreachable authority.** Configure an authority address that does not
   respond, and attempt to timestamp: the run must fail with a clear
   explanation and no output file.
5. **Timestamp does not change the pages.** Timestamp a multi-page document and
   compare the rendered pages before and after: text, images, and layout must
   be unchanged, and the page count must be the same.

---

## Verification checklist (before Phase 1 commits)

1. **AES-support verification (T-SEC-01, T-SEC-02):** confirm which encryption
   strengths the chosen Rust PDF library can actually produce, and adjust the
   T-SEC-01 encryption-strength options to match. Do not ship a strength level
   the library cannot produce.
2. **Digital-signature feasibility spike (T-SEC-08):** find a workable Rust path
   for X.509 signature creation, or keep the tool DEFERRED. Do not promise it
   in Phase 1 or Phase 2.
3. **Timestamp authority configuration (T-SEC-10):** confirm how the user
   configures an authority, what a failed authority response looks like, and
   that the offline-unavailable state is reachable and clearly explained.

## UNDETERMINED

Behaviors that could not be determined from the allowed inputs (the inventory
and the research report §§1.1, 1.2, 2, 7, 8). These are open questions for the
spec team or the boss — they are not specified above and must not be assumed.

1. **Exact encryption algorithms and strength levels (T-SEC-01, T-SEC-02).**
   The allowed inputs confirm only that protection uses "a password and strong
   encryption" and that AES support must be verified. Which algorithms and
   key lengths the app will offer, and which one is the default, are undetermined
   pending the AES-support verification check.
2. **Separate open vs. permissions passwords (T-SEC-01, T-SEC-03).** The allowed
   inputs do not state whether the app distinguishes an open password from a
   permissions password, or uses a single password for both. This spec provides
   for both, but the exact model must be confirmed.
3. **Default permission set (T-SEC-03).** Which permissions are on or off by
   default (in particular whether editing is allowed by default) is not stated
   in the allowed inputs. The full list of permission categories the tool offers
   is also undetermined beyond printing, copying, changing, and form filling.
4. **Boundary between Sanitize and Remove Metadata (T-SEC-05, T-SEC-06).**
   Both tools remove hidden information; the allowed inputs do not settle
   exactly which categories belong to which tool (for example, whether Sanitize
   also removes document properties, and whether Remove Metadata touches
   anything beyond descriptive properties).
5. **Whether Remove Metadata allows keeping individual fields (T-SEC-06).**
   The allowed inputs describe the tool as stripping hidden document properties
   as a whole; per-field selection is undetermined.
6. **What happens to a signature when restrictions are removed (T-SEC-07).**
   The inventory states this tool works on signed files, but the allowed inputs
   do not say whether the signature is preserved (and then fails validation) or
   removed from the output.
7. **Signature appearance defaults (T-SEC-08).** The allowed inputs confirm
   X.509 signing but do not describe the visible signature mark: its default
   form, what it shows, or where it is placed when the user asks for one.
8. **Revocation checking in validation (T-SEC-09).** The allowed inputs do not
   say whether Validate Signature checks certificate revocation (which would
   need network access) or only checks the signature and the certificate's
   validity dates locally. If revocation is checked online, that would be a
   second network exception alongside Timestamp; if not, the report must say so.
9. **Timestamp authority configuration details (T-SEC-10).** The allowed inputs
   confirm RFC 3161 timestamping but do not say how the user configures an
   authority, whether any authority is suggested, how its credentials are
   handled, or what a rejected request's error looks like.
10. **Whether Flatten covers digital signatures (T-SEC-04).** The allowed inputs
    describe flattening form fields and annotations; whether flattening also
    affects signature fields, and what happens to a signed file's signature
    fields when flattened, is undetermined.
11. **Maximum password rules (T-SEC-01, T-SEC-02, T-SEC-07, T-SEC-08).** The
    allowed inputs set no minimum length, character rules, or maximum length
    for any password. No such rules are specified here; they must be decided
    before implementation.
12. **Whether Unlock also clears permission limits (T-SEC-02 vs. T-SEC-07).**
    The allowed inputs describe Unlock as removing the open password and Remove
    Restrictions as dropping password and security limits; the exact overlap —
    whether unlocking also clears permission limits, or only the open password —
    is undetermined.
