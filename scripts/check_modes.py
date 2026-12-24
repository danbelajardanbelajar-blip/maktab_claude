"""Uji mode harakat persis, normal, stem, dan akar pada koleksi Syamilah penuh.

Kebenaran acuan berasal dari maktabah.db (dibuka baca-saja). Tiga kata berurutan
yang berharakat diambil dari halaman acak (seed tetap), lalu dicari sebagai frasa
di kitab asalnya:
  - Kelengkapan: halaman asal harus ditemukan di setiap mode.
  - Ketepatan harakat persis: setiap kata yang disorot harus sama persis dengan
    salah satu kata query (tatwil diabaikan, sesuai bawaan).

Pemakaian: python scripts/check_modes.py [base] [path-maktabah.db] [jumlah]
"""

import json
import random
import re
import sqlite3
import sys
import time
import unicodedata
import urllib.error
import urllib.parse
import urllib.request

sys.stdout.reconfigure(encoding="utf-8")
BASE = (sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8180").rstrip("/") + "/api"
SRC = sys.argv[2] if len(sys.argv) > 2 else "D:/db/maktabah.db"
N = int(sys.argv[3]) if len(sys.argv) > 3 else 30
MODES = ("exact", "normalized", "stem", "root")
PAUSE = 0.26  # batas laju pencarian: 240/menit

WORD = re.compile(r"^[\u0621-\u063A\u0641-\u0652]{4,}$")
MARK = re.compile(r"[\u064B-\u0652]")
SEP = re.compile(r"\n\u00ac?_+[^\s_]{0,20}_{3,}\n|\n_{5,}\n")


def search(q, **kw):
    url = BASE + "/search?" + urllib.parse.urlencode({"q": q, "facets": "0", **kw})
    for _ in range(4):
        time.sleep(PAUSE)
        try:
            with urllib.request.urlopen(url, timeout=60) as r:
                return json.load(r)
        except urllib.error.HTTPError as e:
            if e.code != 429:
                raise RuntimeError(f"{e.code}: {e.read().decode()[:200]}") from e
            time.sleep(5)
    raise RuntimeError("batas laju terus tercapai")


def canon(s):
    return unicodedata.normalize("NFC", s.replace("\u0640", ""))


def sample(con, rng, max_rowid):
    while True:
        row = con.execute("SELECT rowid, book_id, nass FROM pages WHERE rowid = ?", (rng.randint(1, max_rowid),)).fetchone()
        if not row or not row[2]:
            continue
        ws = SEP.split(row[2].replace("\r", "\n"), 1)[0].split(" ")
        runs = [i for i in range(len(ws) - 2) if all(WORD.match(w) and MARK.search(w) for w in ws[i : i + 3])]
        if runs:
            i = rng.choice(runs)
            return row[0], row[1], ws[i : i + 3]


def main():
    con = sqlite3.connect(f"file:{SRC}?mode=ro", uri=True)
    max_rowid = con.execute("SELECT max(rowid) FROM pages").fetchone()[0]
    rng = random.Random(20261223)
    found = dict.fromkeys(MODES, 0)
    unsure = dict.fromkeys(MODES, 0)
    bad_marks, marks, problems = 0, 0, []
    for _ in range(N):
        rid, book, ws = sample(con, rng, max_rowid)
        for m in MODES:
            d = search('"' + " ".join(ws) + '"', mode=m, book=book, size=100)
            if any(h["page_id"] == rid for h in d["hits"]):
                found[m] += 1
            elif d["counts"]["segments"] > len(d["hits"]):
                unsure[m] += 1  # halaman asal mungkin di luar 100 hasil pertama
            else:
                problems.append(f"{m}: halaman {rid} (kitab {book}) tidak ditemukan: {' '.join(ws)}")
            if m == "exact":
                want = {canon(w) for w in ws}
                for h in d["hits"]:
                    for part in (h["snippet"], h.get("foot_snippet")):
                        for f in (part or {}).get("fragments", []):
                            if f.get("hl"):
                                marks += 1
                                if not {canon(x) for x in f["text"].split()} <= want:
                                    bad_marks += 1
                                    problems.append(f"exact: sorotan salah {f['text']!r}, query {ws}")
    con.close()
    for m in MODES:
        print(f"{m:<11} halaman asal ditemukan {found[m]}/{N}" + (f", {unsure[m]} di luar 100 hasil" if unsure[m] else ""))
    print(f"harakat persis: {marks - bad_marks}/{marks} sorotan sama persis")
    for p in problems[:15]:
        print("  ✗", p)
    print("LOLOS" if not problems else f"{len(problems)} MASALAH")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
