# Spike B — cross-producer encryption check with pypdf 7.2.0 (independent
# producer/reader; runs in /tmp/spikeb-venv). Two directions:
#  A) pypdf encrypts -> lopdf (via the spike probe binary) opens.
#  B) lopdf-encrypted outputs -> pypdf opens with user and owner passwords.
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
FIX = HERE / ".." / ".." / "fixtures"
OUT = HERE / "out"
PROBE = HERE / "target" / "release" / "spike-b-lopdf"
BASE = FIX / "spike-b-base-3page.pdf"
USER = "user-pass"
OWNER = "owner-pass"

from pypdf import PdfReader, PdfWriter  # noqa: E402


def pypdf_encrypt(algo, dst):
    r = PdfReader(str(BASE))
    w = PdfWriter()
    for p in r.pages:
        w.add_page(p)
    w.encrypt(user_password=USER, owner_password=OWNER, algorithm=algo)
    with open(dst, "wb") as f:
        w.write(f)
    return dst


def lopdf_probe(path, pw):
    r = subprocess.run([str(PROBE), "probe-pw", str(path), pw],
                       capture_output=True, text=True, timeout=60)
    return (r.stdout + r.stderr).strip()


def pypdf_open(path, pw):
    try:
        r = PdfReader(str(path))
        if r.is_encrypted:
            ok = r.decrypt(pw)
            if not ok:
                return f"decrypt({pw!r}) -> FAILED (returned {ok})"
        txt = "".join((p.extract_text() or "") for p in r.pages)
        return f"pages={len(r.pages)} alpha={'Spike B page one alpha' in txt}"
    except Exception as e:  # noqa: BLE001 - report any failure as data
        return f"EXCEPTION {type(e).__name__}: {e}"


def main():
    print("== A) pypdf encrypts, lopdf opens ==")
    for algo in ("RC4-40", "RC4-128", "AES-128", "AES-256"):
        dst = OUT / f"cross-pypdf-{algo.lower()}.pdf"
        try:
            pypdf_encrypt(algo, dst)
            print(f"[{algo}] pypdf write OK ({dst.stat().st_size} B)")
        except Exception as e:  # noqa: BLE001
            print(f"[{algo}] pypdf write FAILED: {type(e).__name__}: {e}")
            continue
        print(f"  lopdf user-pw : {lopdf_probe(dst, USER)}")
        print(f"  lopdf owner-pw: {lopdf_probe(dst, OWNER)}")
        print(f"  lopdf wrong-pw: {lopdf_probe(dst, 'wrong-pass')}")
    print("== B) lopdf encrypts, pypdf opens ==")
    for name in ("v1-rc4-40", "v2-rc4-40", "v2-rc4-128", "v4-aes-128", "v5-aes-256-r6"):
        path = OUT / f"enc-{name}.pdf"
        if not path.exists():
            print(f"[{name}] MISSING {path}")
            continue
        print(f"[{name}] pypdf user-pw : {pypdf_open(path, USER)}")
        print(f"[{name}] pypdf owner-pw: {pypdf_open(path, OWNER)}")
        print(f"[{name}] pypdf wrong-pw: {pypdf_open(path, 'wrong-pass')}")


if __name__ == "__main__":
    main()
