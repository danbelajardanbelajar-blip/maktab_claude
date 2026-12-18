"""Evaluasi relevansi otomatis (known-item search) pada koleksi Syamilah.

Belum ada set query yang dinilai manusia. Skrip ini memakai metode known-item:
query dibentuk dari sebuah dokumen, dan dokumen itu harus ditemukan di posisi atas.
Metode ini mengukur kemampuan menemukan teks yang diingat sebagian, bukan
relevansi topikal; evaluasi topikal tetap memerlukan penilaian manusia.

Set uji (deterministik, seed tetap):
  A. 4 kata acak berurutan dari halaman → halaman asal harus muncul (AND, tanpa tanda kutip)
  B. 2 kata berurutan → halaman asal (lebih sulit: kata lebih umum)
  C. 4 kata yang sama dengan variasi alif/ta marbutah dihapus (alif→ا, ة→ه) + penyatuan huruf aktif
  D. Judul kitab → hasil dari kitab itu sendiri

Metrik: Recall@1, Recall@10, MRR@10. Tambahan:
  - A_top1_memuat_urutan: hasil teratas memuat keempat kata persis berurutan
    (teks Syamilah banyak berulang antar-kitab, sehingga halaman asal bukan
    satu-satunya jawaban benar).
  - D_judul_kitab_dengan_kotak_judul: kitab ditemukan di hasil atau di kotak
    "Judul kitab yang cocok" (title_matches).

Pemakaian: python scripts/eval_relevance.py [base] [path-maktabah.db] [jumlah]
"""

import json
import random
import re
import sqlite3
import sys
import time
import urllib.parse
import urllib.request

BASE = (sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8180").rstrip("/") + "/api"
SRC = sys.argv[2] if len(sys.argv) > 2 else "D:/db/maktabah.db"
N = int(sys.argv[3]) if len(sys.argv) > 3 else 150
SEED = 20261218
PAUSE = 0.27  # tetap di bawah batas laju pencarian (240/menit)

ARABIC_WORD = re.compile(r"^[\u0621-\u064A]{3,}$")
DIACRITICS = re.compile(r"[\u064B-\u0652\u0670\u0640]")
SEP = re.compile(r"\n\u00ac?_+[^\s_]{0,20}_{3,}\n|\n_{5,}\n")


def body_of(nass: str) -> str:
    text = nass.replace("\r\n", "\n").replace("\r", "\n")
    return SEP.split(text, 1)[0]


def words_of(text: str):
    out = []
    for w in re.split(r"[\s\u060C\u061B\u061F.,:;!?()\[\]{}\"'«»\-–]+", DIACRITICS.sub("", text)):
        out.append(w if ARABIC_WORD.match(w) else None)
    return out


def search(q: str, **kw):
    params = {"q": q, "size": 10, "facets": "0", **kw}
    url = BASE + "/search?" + urllib.parse.urlencode(params)
    for attempt in range(3):
        try:
            with urllib.request.urlopen(url, timeout=60) as r:
                return json.load(r)
        except urllib.error.HTTPError as e:
            if e.code == 429:
                time.sleep(5)
                continue
            if e.code == 400:
                return None
            raise
    return None


def rank(hits, pred):
    for i, h in enumerate(hits, 1):
        if pred(h):
            return i
    return None


def metrics(ranks):
    n = len(ranks)
    if not n:
        return {}
    r1 = sum(1 for r in ranks if r == 1) / n
    r10 = sum(1 for r in ranks if r and r <= 10) / n
    mrr = sum(1 / r for r in ranks if r) / n
    return {"n": n, "recall@1": round(r1, 3), "recall@10": round(r10, 3), "mrr@10": round(mrr, 3)}


def page_words(page_id):
    url = BASE + f"/pages/{page_id}"
    with urllib.request.urlopen(url, timeout=60) as r:
        d = json.load(r)
    return [w for w in words_of(d["text"]) if w]


def contains_seq(ws, seq):
    n = len(seq)
    return any(ws[i : i + n] == seq for i in range(len(ws) - n + 1))


def fold(w: str) -> str:
    return re.sub("[أإآ]", "ا", w).replace("ة", "ه")


def main():
    rng = random.Random(SEED)
    con = sqlite3.connect(f"file:{SRC}?mode=ro", uri=True)
    max_rowid = con.execute("SELECT max(rowid) FROM pages").fetchone()[0]
    samples = []
    while len(samples) < N:
        rid = rng.randint(1, max_rowid)
        row = con.execute("SELECT rowid, book_id, nass FROM pages WHERE rowid = ?", (rid,)).fetchone()
        if not row or not row[2]:
            continue
        ws = words_of(body_of(row[2]))
        runs = [i for i in range(len(ws) - 4) if all(ws[i : i + 4])]
        if len(runs) < 3:
            continue
        i = runs[rng.randrange(len(runs))]
        samples.append((row[0], row[1], ws[i : i + 4]))
    books = con.execute("SELECT bkid, bk FROM books_meta").fetchall()
    rng.shuffle(books)
    title_samples = []
    for bkid, title in books:
        ws = [w for w in words_of(title or "") if w]
        if len(ws) >= 2:
            title_samples.append((bkid, " ".join(ws[:4])))
        if len(title_samples) >= N // 2:
            break
    con.close()

    sets = {"A_4kata": [], "B_2kata": [], "C_4kata_varian_ejaan": [], "D_judul_kitab": [], "D_judul_kitab_dengan_kotak_judul": []}
    top1_seq = []
    lat = []
    t0 = time.time()
    for rid, _book, w in samples:
        for name, q, kw in (
            ("A_4kata", " ".join(w), {}),
            ("B_2kata", " ".join(w[1:3]), {}),
            ("C_4kata_varian_ejaan", " ".join(fold(x) for x in w), {"fold": "alif,ta"}),
        ):
            d = search(q, **kw)
            time.sleep(PAUSE)
            if d is None:
                sets[name].append(None)
                continue
            lat.append(d["took"]["engine_ms"])
            sets[name].append(rank(d["hits"], lambda h: h["page_id"] == rid))
            if name == "A_4kata" and d["hits"]:
                top1_seq.append(contains_seq(page_words(d["hits"][0]["page_id"]), w))
    for bkid, q in title_samples:
        d = search(q)
        time.sleep(PAUSE)
        if d is None:
            sets["D_judul_kitab"].append(None)
            continue
        lat.append(d["took"]["engine_ms"])
        r = rank(d["hits"], lambda h: h["book"]["id"] == bkid)
        sets["D_judul_kitab"].append(r)
        in_box = any(b["id"] == bkid for b in d.get("title_matches", []))
        sets["D_judul_kitab_dengan_kotak_judul"].append(1 if in_box else r)

    result = {
        "base": BASE,
        "seed": SEED,
        "queries": sum(len(v) for v in sets.values()),
        "seconds": round(time.time() - t0),
        "engine_ms_median": sorted(lat)[len(lat) // 2] if lat else None,
        "sets": {k: metrics(v) for k, v in sets.items()},
        "A_top1_memuat_urutan": round(sum(top1_seq) / len(top1_seq), 3) if top1_seq else None,
    }
    print(json.dumps(result, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
