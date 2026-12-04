#!/usr/bin/env python3
"""Spike A — fixture generator (Tesseract OSD verification).

Generates, from scratch, in ~/workspace/pdf-all-in-one-247/fixtures/:
  text-4rot.pdf        4 pages, real text layer, displayed rotations 0/90/180/270
  scan-4rot.pdf        4 pages, image-only (no text layer), same 4 rotations
  scan-lowtext-90.pdf  1 page, one short line only, displayed 90 deg CW
  scan-nearblank-0.pdf 1 page, completely blank white page

All prose is freshly written for this spike. No file is copied from anywhere.
Method: hand-written minimal PDFs (Helvetica Type1, Tm rotation matrices for
text; FlateDecode RGB XObjects for raster pages). No PDF library is used.

Rotation convention used by this generator (verified visually after render):
  "displayed R deg CW" = the page as rendered on screen is rotated R degrees
  clockwise away from upright. For text pages the rotation is applied inside
  the content stream (Tm) with /Rotate 0; for scanned pages the raster image
  itself is rotated and the page MediaBox matches the image aspect.
"""
import math, zlib, os
from PIL import Image, ImageDraw, ImageFont

OUT = os.path.expanduser("~/workspace/pdf-all-in-one-247/fixtures")
os.makedirs(OUT, exist_ok=True)

# ---------------------------------------------------------------- body text
BODY = [
    "The river road runs north past the old mill and the stone bridge,",
    "where the market stalls open early every morning of the week.",
    "A letter arrived yesterday from the harbour office, asking for",
    "the cargo list, the crew names, and the planned date of return.",
    "Nobody expected the weather to turn so quickly after midday,",
    "but the rain stopped before evening and the sky cleared again.",
    "The workshop keeps a careful record of every tool, every spare",
    "part, and every repair, filed by date and by machine number.",
    "When the new season begins, the team will count the stock,",
    "check the shelves, and order whatever the list says is missing.",
    "This page is part of a rotation test: the text on this page is",
    "drawn at a known angle so orientation detection can be checked.",
]
SHORT_LINE = "See page 12."

def esc(s):
    return s.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)")

# ---------------------------------------------------------------- PDF writer
class PdfWriter:
    def __init__(self):
        self.objs = []  # list of bytes, 1-based object numbers

    def add(self, body: bytes) -> int:
        self.objs.append(body)
        return len(self.objs)

    def build(self, root_obj: int) -> bytes:
        out = bytearray(b"%PDF-1.4\n")
        offsets = [0]
        for i, body in enumerate(self.objs, start=1):
            offsets.append(len(out))
            out += ("%d 0 obj\n" % i).encode() + body + b"\nendobj\n"
        xref_pos = len(out)
        out += ("xref\n0 %d\n" % (len(self.objs) + 1)).encode()
        out += b"0000000000 65535 f \n"
        for off in offsets[1:]:
            out += ("%010d 00000 n \n" % off).encode()
        out += ("trailer\n<< /Size %d /Root %d 0 R >>\nstartxref\n%d\n%%%%EOF\n"
                % (len(self.objs) + 1, root_obj, xref_pos)).encode()
        return bytes(out)

# ---------------------------------------------------------------- text PDF
def text_page_content(rotation_cw: int, label: str):
    """Content stream drawing BODY lines rotated so the page displays
    rotation_cw degrees clockwise from upright. /Rotate stays 0."""
    alpha = math.radians((360 - rotation_cw) % 360)  # PDF-space CCW angle
    ca, sa = math.cos(alpha), math.sin(alpha)
    cx, cy = 306.0, 396.0  # page centre (Letter 612x792)
    lines = [label] + BODY
    ops = []
    for i, line in enumerate(lines):
        # upright local layout: start (72, 700), step down 22 pt per line
        lx, ly = 72.0, 700.0 - 22.0 * i
        dx, dy = lx - cx, ly - cy
        ex = cx + dx * ca - dy * sa
        ey = cy + dx * sa + dy * ca
        ops.append("BT /F1 13 Tf %.4f %.4f %.4f %.4f %.2f %.2f Tm (%s) Tj ET"
                   % (ca, sa, -sa, ca, ex, ey, esc(line)))
    return ("\n".join(ops)).encode()

def make_text_pdf(path, rotations, rotate_entries=None):
    """rotations: list of displayed-CW rotations, one per page.
    rotate_entries: optional list of /Rotate values to store per page."""
    w = PdfWriter()
    font_id = w.add(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    page_ids, content_ids = [], []
    for idx, rot in enumerate(rotations):
        label = ("Rotation test page: this page displays %d degrees clockwise "
                 "from upright." % rot)
        content = text_page_content(rot, label)
        cid = w.add(b"<< /Length %d >>\nstream\n" % len(content) + content + b"\nendstream")
        content_ids.append(cid)
        page_ids.append(None)  # placeholder, filled below
    pages_id = len(w.objs) + len(rotations) + 1  # pages obj comes after page objs
    # page objects need the pages-object number; create them now
    kids = []
    for idx, rot in enumerate(rotations):
        rot_entry = ""
        if rotate_entries and rotate_entries[idx]:
            rot_entry = " /Rotate %d" % rotate_entries[idx]
        pid = w.add(("<< /Type /Page /Parent %d 0 R /MediaBox [0 0 612 792]%s "
                     "/Resources << /Font << /F1 %d 0 R >> >> /Contents %d 0 R >>"
                     % (pages_id, rot_entry, font_id, content_ids[idx])).encode())
        page_ids[idx] = pid
        kids.append("%d 0 R" % pid)
    pages = w.add(("<< /Type /Pages /Kids [%s] /Count %d >>"
                   % (" ".join(kids), len(rotations))).encode())
    assert pages == pages_id, (pages, pages_id)
    catalog = w.add(("<< /Type /Catalog /Pages %d 0 R >>" % pages).encode())
    with open(path, "wb") as f:
        f.write(w.build(catalog))
    print("wrote", path, len(rotations), "pages")

# ---------------------------------------------------------------- scanned PDF
FONT = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 30)

def draw_text_image(lines, size=(1275, 1650)):
    img = Image.new("RGB", size, "white")
    d = ImageDraw.Draw(img)
    y = 120
    for line in lines:
        d.text((90, y), line, fill="black", font=FONT)
        y += 52
    return img

def make_scan_pdf(path, rotations, lowtext=None, blank=False, rotate_entries=None,
                  fewlines=None):
    """Image-only pages. rotations: displayed-CW degrees per page.
    lowtext: if set, page holds only that one short line. blank: white page.
    fewlines: if set, page holds exactly those lines (medium-text probe).
    rotate_entries: optional stored /Rotate values per page (mapping checks)."""
    w = PdfWriter()
    page_ids = []
    for idx, rot in enumerate(rotations):
        if blank:
            img = Image.new("RGB", (1275, 1650), "white")
        elif lowtext is not None:
            img = draw_text_image([lowtext])
        elif fewlines is not None:
            img = draw_text_image(fewlines)
        else:
            label = ("Rotation test page: this page displays %d degrees clockwise "
                     "from upright." % rot)
            img = draw_text_image([label] + BODY)
        # PIL rotate() is CCW; displayed CW R == rotate(-R)
        img = img.rotate(-rot, expand=True)
        raw = img.tobytes()
        comp = zlib.compress(raw, 6)
        iw, ih = img.size
        xobj = w.add(("<< /Type /XObject /Subtype /Image /Width %d /Height %d "
                      "/ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode "
                      "/Length %d >>\nstream\n" % (iw, ih, len(comp))).encode()
                     + comp + b"\nendstream")
        # page size follows image aspect: portrait for 0/180, landscape for 90/270
        pw, ph = (612, 792) if rot in (0, 180) else (792, 612)
        content = ("q %d 0 0 %d 0 0 cm /Im0 Do Q" % (pw, ph)).encode()
        cid = w.add(b"<< /Length %d >>\nstream\n" % len(content) + content + b"\nendstream")
        rot_entry = ""
        if rotate_entries and rotate_entries[idx]:
            rot_entry = " /Rotate %d" % rotate_entries[idx]
        page_ids.append((xobj, cid, pw, ph, rot_entry))
    pages_id = len(w.objs) + len(rotations) + 1
    kids = []
    for (xobj, cid, pw, ph, rot_entry) in page_ids:
        pid = w.add(("<< /Type /Page /Parent %d 0 R /MediaBox [0 0 %d %d]%s "
                     "/Resources << /XObject << /Im0 %d 0 R >> >> /Contents %d 0 R >>"
                     % (pages_id, pw, ph, rot_entry, xobj, cid)).encode())
        kids.append("%d 0 R" % pid)
    pages = w.add(("<< /Type /Pages /Kids [%s] /Count %d >>"
                   % (" ".join(kids), len(rotations))).encode())
    assert pages == pages_id
    catalog = w.add(("<< /Type /Catalog /Pages %d 0 R >>" % pages).encode())
    with open(path, "wb") as f:
        f.write(w.build(catalog))
    print("wrote", path, len(rotations), "pages")

# ---------------------------------------------------------------- build all
make_text_pdf(os.path.join(OUT, "text-4rot.pdf"), [0, 90, 180, 270])
make_scan_pdf(os.path.join(OUT, "scan-4rot.pdf"), [0, 90, 180, 270])
make_scan_pdf(os.path.join(OUT, "scan-lowtext-90.pdf"), [90], lowtext=SHORT_LINE)
make_scan_pdf(os.path.join(OUT, "scan-nearblank-0.pdf"), [0], blank=True)
# Threshold probes: medium-text pages (few lines / one full line).
make_scan_pdf(os.path.join(OUT, "scan-fewlines-90.pdf"), [90],
              fewlines=["The river road runs north past the old mill,",
                        "where the market stalls open early every morning.",
                        "A letter arrived yesterday from the harbour office."])
make_scan_pdf(os.path.join(OUT, "scan-oneline-270.pdf"), [270],
              fewlines=["The river road runs north past the old mill and the stone bridge."])
print("done")
