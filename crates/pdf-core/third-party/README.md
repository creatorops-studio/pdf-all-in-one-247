# Third-party files bundled into `pdf-core` (M20)

These files are compiled into the binary (via `include_bytes!`) and
are **not** the project's own code. Each keeps its own licence:

## Liberation fonts (`fonts/Liberation*.ttf`, 12 files, ~4.2 MB)

- **What:** Liberation Sans / Serif / Mono, Regular + Bold +
  Italic + BoldItalic — metric-compatible with Arial, Times New
  Roman and Courier, which is why PDF/A font embedding can swap
  them in for the standard-14 fonts without reflowing the text.
- **Source:** the `fonts-liberation` Debian package (upstream
  https://github.com/liberationfonts), copied from
  `/usr/share/fonts/truetype/liberation/` on 9/12/2026.
- **Licence:** SIL Open Font License 1.1 — full text in
  `fonts/LICENSE-Liberation.txt` (the Debian copyright file, which
  reproduces the OFL text). The OFL allows redistribution and
  embedding in documents; the Reserved Font Names (Liberation)
  are kept.
- **Why vendored:** PDF/A requires every font program to be
  embedded in the file. The fonts must be available at conversion
  time on any machine, including a fresh Windows install with no
  fonts of its own — so they ship inside the binary.

## sRGB output-intent profile (`srgb.icc`, 6,922 bytes)

- **What:** the sRGB IEC 61966-2.1 profile used as the PDF/A
  OutputIntent (`DestOutputProfile`).
- **Source:** the `icc-profiles-free 2.0.1+dfsg-1.1` Debian package
  (`/usr/share/color/icc/sRGB.icc`), downloaded with
  `apt-get download` on 9/12/2026 (header checked: `mntr`,
  colour space `RGB`, PCS `XYZ`, size field 6922).
- **Licence:** zlib/libpng licence — full text in
  `LICENSE-sRGB-icc.txt` (the Debian copyright file). Free to
  redistribute, including inside a commercial product.
