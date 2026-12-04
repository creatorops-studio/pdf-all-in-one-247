#!/usr/bin/env python3
"""Generate spike-d-form-1field.pdf — 1-page Letter PDF with a single
AcroForm text field ("FullName"), hand-written minimal PDF with a small
xref-table writer. Fresh file written for Spike D; no PDF library used.
Field rect [72 700 300 720] (PDF points, bottom-left origin).
Also writes a visible label "Name:" above the field.
"""
import hashlib

OUT = "/home/hatch/workspace/pdf-all-in-one-247/fixtures/spike-d-form-1field.pdf"

objects = {}
objects[1] = b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /NeedAppearances true >> >>"
objects[2] = b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>"
objects[3] = (
    b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
    b"/Resources << /Font << /F1 5 0 R >> >> /Contents 6 0 R /Annots [4 0 R] >>"
)
# Combined field + widget annotation (single object is both).
objects[4] = (
    b"<< /Type /Annot /Subtype /Widget /FT /Tx /T (FullName) /V () "
    b"/DA (0 0 1 rg /Helv 12 Tf 0 g) /Rect [72 700 300 720] /F 4 "
    b"/BS << /W 1 /S /S >> /MK << /BC [0 0 0] /BG [1 1 1] >> >>"
)
objects[5] = b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"
stream = b"BT /F1 12 Tf 72 750 Td (Name:) Tj ET"
objects[6] = b"<< /Length %d >>\nstream\n" % len(stream) + stream + b"\nendstream"

buf = bytearray(b"%PDF-1.4\n")
offsets = {}
for num in sorted(objects):
    offsets[num] = len(buf)
    buf += b"%d 0 obj\n" % num + objects[num] + b"\nendobj\n"
xref_pos = len(buf)
n = max(objects) + 1
buf += b"xref\n0 %d\n" % n
buf += b"0000000000 65535 f \n"
for num in range(1, n):
    buf += b"%010d 00000 n \n" % offsets[num]
buf += (
    b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (n, xref_pos)
)
open(OUT, "wb").write(bytes(buf))
print(OUT, len(buf), "bytes md5", hashlib.md5(bytes(buf)).hexdigest())
