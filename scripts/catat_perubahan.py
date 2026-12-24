#!/usr/bin/env python3
"""Catat perubahan yang sudah di-stage ke docs/LOG_PERUBAHAN.md.

Pemakaian (dari akar proyek, setelah `git add` dan sebelum `git commit`):
    python scripts/catat_perubahan.py "Judul perubahan" [--alasan "..."] [--uji "..."]

Untuk setiap berkas dicatat waktu penyuntingan terakhir (sampai detik), nomor
baris pada versi baru, dan bagian (fungsi/bab) yang berubah. Entri terbaru di
atas. Berkas log di-stage otomatis agar ikut dalam commit yang sama.
"""
import argparse
import os
import re
import subprocess
import sys
from datetime import datetime

LOG = "docs/LOG_PERUBAHAN.md"
MARK = "<!-- entri terbaru di bawah baris ini -->"
HEAD = f"""# Log Perubahan Rinci

Dibuat oleh `scripts/catat_perubahan.py`. Ringkasan per versi ada di `CHANGELOG.md`.
Nomor baris mengacu pada versi berkas di commit entri tersebut, dan waktu berkas
adalah waktu simpan terakhir di komputer penyunting.

{MARK}
"""
HUNK = re.compile(r"^@@ -\d+(?:,(\d+))? \+(\d+)(?:,(\d+))? @@ ?(.*)$")


def git(*args: str) -> str:
    return subprocess.run(["git", "-c", "core.quotepath=off", *args], check=True, capture_output=True, encoding="utf-8", errors="replace").stdout


def hunks(path: str) -> list[str]:
    out = []
    for line in git("diff", "--cached", "--no-renames", "-U0", "--", path).splitlines():
        m = HUNK.match(line)
        if not m:
            continue
        old, start, new = int(m[1] or 1), int(m[2]), int(m[3] or 1)
        where = f"baris {start}" if new <= 1 else f"baris {start}–{start + new - 1}"
        if new == 0:
            where = f"setelah baris {start}"
        part = m[4].strip().replace("`", "'")[:90]
        out.append(f"  - {where} (+{new}/−{old})" + (f" · `{part}`" if part else ""))
    return out


def main() -> None:
    ap = argparse.ArgumentParser(description="Catat perubahan yang di-stage.")
    ap.add_argument("judul")
    ap.add_argument("--alasan", default="")
    ap.add_argument("--uji", default="")
    a = ap.parse_args()
    os.chdir(git("rev-parse", "--show-toplevel").strip())
    rows = [r.split("\t", 1) for r in git("diff", "--cached", "--no-renames", "--name-status").splitlines()]
    rows = [(s, p) for s, p in rows if p != LOG]
    if not rows:
        sys.exit("Tidak ada perubahan yang di-stage (jalankan git add dulu).")
    now = datetime.now().astimezone().strftime("%Y-%m-%d %H:%M:%S %z")
    out = [f"## {now} — {a.judul}", ""]
    if a.alasan:
        out += [f"**Alasan:** {a.alasan}", ""]
    if a.uji:
        out += [f"**Verifikasi:** {a.uji}", ""]
    label = {"A": "baru", "M": "diubah", "D": "dihapus"}
    for status, path in rows:
        t = datetime.fromtimestamp(os.path.getmtime(path)).strftime("%Y-%m-%d %H:%M:%S") if os.path.exists(path) else "-"
        out.append(f"- **`{path}`** ({label.get(status, status)}, disimpan {t})")
        out += hunks(path) if status == "M" else []
    entry = "\n".join(out) + "\n"
    text = open(LOG, encoding="utf-8").read() if os.path.exists(LOG) else HEAD
    if MARK not in text:
        sys.exit(f"Penanda tidak ditemukan di {LOG}")
    text = text.replace(MARK, f"{MARK}\n\n{entry.rstrip()}", 1)
    with open(LOG, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    git("add", LOG)
    print(f"{len(rows)} berkas dicatat di {LOG}")


if __name__ == "__main__":
    main()
