# Spike B — fixture generator (freshly written for this spike).
# Builds minimal, hand-written PDFs with a small xref-table writer.
# No PDF library, no copied files. Run from the spike directory:
#   python3 gen_fixtures.py
# Outputs go to ../../fixtures/ (spike-b-* names; spike A entries untouched).
import hashlib
import os
import zlib

FIX = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "fixtures"))

USER = "user-pass"
OWNER = "owner-pass"


def esc(text):
    return text.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)")


def build_pdf(objects, root_id, info_id=None, version="1.7"):
    """objects: dict id -> bytes of the object body (without 'N 0 obj' wrapper)."""
    out = bytearray()
    out += f"%PDF-{version}\n%\xe2\xe3\xcf\xd3\n".encode("latin-1")
    offsets = {}
    for oid in sorted(objects):
        offsets[oid] = len(out)
        out += f"{oid} 0 obj\n".encode()
        out += objects[oid]
        out += b"\nendobj\n"
    xref_pos = len(out)
    max_id = max(objects)
    out += b"xref\n"
    out += f"0 {max_id + 1}\n".encode()
    out += b"0000000000 65535 f \n"
    for oid in range(1, max_id + 1):
        if oid in offsets:
            out += f"{offsets[oid]:010d} 00000 n \n".encode()
        else:
            out += b"0000000000 65535 f \n"
    trailer = f"trailer\n<< /Size {max_id + 1} /Root {root_id} 0 R".encode()
    if info_id is not None:
        trailer += f" /Info {info_id} 0 R".encode()
    # Fixed /ID: real-world files carry one, and lopdf's R2-R4 key derivation
    # requires the first /ID element (see spike report). A no-/ID variant is
    # generated separately by build_pdf_no_id().
    trailer += b" /ID [<0123456789ABCDEF0123456789ABCDEF> <0123456789ABCDEF0123456789ABCDEF>]"
    trailer += b" >>\nstartxref\n" + str(xref_pos).encode() + b"\n%%EOF\n"
    out += trailer
    return bytes(out)


def build_pdf_no_id(objects, root_id, info_id=None, version="1.7"):
    """Same as build_pdf but with NO /ID in the trailer (defect probe)."""
    data = bytearray(build_pdf(objects, root_id, info_id, version))
    marker = b" /ID [<0123456789ABCDEF0123456789ABCDEF> <0123456789ABCDEF0123456789ABCDEF>]"
    assert marker in data
    return bytes(data.replace(marker, b""))


def text_page_doc(pages, title, author, rotate_list=None, version="1.7"):
    """pages: list of text strings, one per page. Returns PDF bytes."""
    objects = {}
    n = len(pages)
    font_id = 1
    objects[font_id] = b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"
    pages_id = 2
    catalog_id = 3
    info_id = 4
    next_id = 5
    page_ids = []
    for i, text in enumerate(pages):
        content = (
            f"BT /F1 24 Tf 72 720 Td ({esc(text)}) Tj ET"
        ).encode("latin-1")
        comp = zlib.compress(content)
        cid = next_id
        next_id += 1
        objects[cid] = (
            f"<< /Length {len(comp)} /Filter /FlateDecode >>\nstream\n".encode("latin-1")
            + comp
            + b"\nendstream"
        )
        pid = next_id
        next_id += 1
        rot = ""
        if rotate_list and rotate_list[i]:
            rot = f" /Rotate {rotate_list[i]}"
        objects[pid] = (
            f"<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 612 792]"
            f" /Resources << /Font << /F1 {font_id} 0 R >> >>"
            f" /Contents {cid} 0 R{rot} >>"
        ).encode("latin-1")
        page_ids.append(pid)
    kids = " ".join(f"{pid} 0 R" for pid in page_ids)
    objects[pages_id] = (
        f"<< /Type /Pages /Kids [{kids}] /Count {n} >>".encode("latin-1")
    )
    objects[catalog_id] = (
        f"<< /Type /Catalog /Pages {pages_id} 0 R >>".encode("latin-1")
    )
    objects[info_id] = (
        f"<< /Title ({esc(title)}) /Author ({esc(author)})"
        f" /Creator (spike-b-gen) /Producer (spike-b-gen 1.0)"
        f" /CreationDate (D:20260101000000Z)"
        f" /ModDate (D:20260101000000Z) >>"
    ).encode("latin-1")
    return build_pdf(objects, catalog_id, info_id, version)


def _strip_id(data):
    marker = b" /ID [<0123456789ABCDEF0123456789ABCDEF> <0123456789ABCDEF0123456789ABCDEF>]"
    assert marker in data
    return data.replace(marker, b"")


def write(name, data):
    path = os.path.join(FIX, name)
    with open(path, "wb") as f:
        f.write(data)
    print(f"{name}: {len(data)} B md5={hashlib.md5(data).hexdigest()}")
    return path


def main():
    os.makedirs(FIX, exist_ok=True)
    base3 = text_page_doc(
        ["Spike B page one alpha", "Spike B page two bravo", "Spike B page three charlie"],
        "Spike B Base Document", "Spike B Author",
    )
    write("spike-b-base-3page.pdf", base3)
    base2 = text_page_doc(
        ["Spike B page four delta", "Spike B page five echo"],
        "Spike B Second Document", "Spike B Author",
    )
    write("spike-b-base-2page.pdf", base2)
    rot = text_page_doc(
        ["Spike B rotated page north", "Spike B rotated page east",
         "Spike B rotated page south", "Spike B rotated page west"],
        "Spike B Rotated Document", "Spike B Author",
        rotate_list=[90, 180, 270, 0],
    )
    write("spike-b-rotated-4page.pdf", rot)
    big = text_page_doc(
        [f"Spike B big document page {i + 1} of 200" for i in range(200)],
        "Spike B Big Document", "Spike B Author",
    )
    write("spike-b-big-200page.pdf", big)

    # Zero-page PDF: Pages node with Count 0 and no kids.
    objects = {
        1: b"<< /Type /Pages /Kids [] /Count 0 >>",
        2: b"<< /Type /Catalog /Pages 1 0 R >>",
    }
    write("spike-b-zero-page.pdf", build_pdf(objects, 2))

    # No-/ID variant of the 3-page base file (MissingFileID probe for R2-R4).
    write("spike-b-no-id-3page.pdf", _strip_id(base3))

    # Truncated PDF: first 55% of the 3-page file (cuts mid-object, no xref).
    write("spike-b-truncated.pdf", base3[: int(len(base3) * 0.55)])

    # Broken xref: same file but the first real xref offset is corrupted.
    broken = bytearray(base3)
    idx = base3.find(b"xref\n")
    # Offset of object 1 sits on the line after "0 N"; corrupt its digits.
    line_start = base3.find(b"0000000000 65535 f", idx)
    assert line_start > 0
    # The next line is object 1's offset; overwrite its 10 digits with 9999999999.
    obj1 = base3.find(b"\n", line_start) + 1
    broken[obj1:obj1 + 10] = b"9999999999"
    write("spike-b-broken-xref.pdf", bytes(broken))

    # Deeply nested object: catalog carries /SpikeDeep -> nested arrays.
    for depth in (2000, 20000):
        nested = b"[" * depth + b"42" + b"]" * depth
        objects = {
            1: b"<< /Type /Pages /Kids [] /Count 0 >>",
            2: b"<< /Type /Catalog /Pages 1 0 R /SpikeDeep " + nested + b" >>",
        }
        write(f"spike-b-nested-{depth}.pdf", build_pdf(objects, 2))


if __name__ == "__main__":
    main()
