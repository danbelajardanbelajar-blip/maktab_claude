"""Uji asap API untuk koleksi Maktabah Syamilah (SHAMELA_DB).

Pemakaian:  python scripts/smoke_shamela.py [base] [path-maktabah.db]
            (bawaan: http://127.0.0.1:8180  D:/db/maktabah.db)

Selain memeriksa endpoint publik, skrip ini memastikan berkas sumber tidak
berubah (ukuran & waktu modifikasi sama sebelum dan sesudah uji).
"""

import json
import os
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

BASE = (sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8180").rstrip("/") + "/api"
SRC = sys.argv[2] if len(sys.argv) > 2 else "D:/db/maktabah.db"
sys.stdout.reconfigure(encoding="utf-8")  # konsol Windows bisa cp1256
failures = 0
nonce = int(time.time())  # ukuran halaman berbeda → lewati cache hasil


def get(path, expect=200):
    t = time.time()
    try:
        with urllib.request.urlopen(BASE + path, timeout=60) as r:
            body, status = r.read(), r.status
    except urllib.error.HTTPError as e:
        body, status = e.read(), e.code
    ms = (time.time() - t) * 1000
    data = json.loads(body) if body[:1] in (b"{", b"[") else body.decode()
    if status != expect:
        raise AssertionError(f"{path}: status {status}, diharapkan {expect}: {str(data)[:200]}")
    return data, ms


def check(name, fn):
    global failures
    try:
        info = fn()
        print(f"  \u2713 {name}" + (f"  ({info})" if info else ""))
    except Exception as e:  # noqa: BLE001
        failures += 1
        print(f"  \u2717 {name}: {e}")


def q(s, **kw):
    params = {"q": s, "size": 20 + (nonce % 50), **kw}
    return "/search?" + urllib.parse.urlencode(params)


stat_before = os.stat(SRC) if os.path.exists(SRC) else None


def t_settings():
    d, _ = get("/settings")
    assert d["source"]["kind"] == "shamela" and d["source"]["read_only"], d["source"]
    assert d["source"]["modes"] in (["normalized"], ["exact", "normalized", "stem", "root"]), d["source"]
    return "indeks diperluas" if "exact" in d["source"]["modes"] else "indeks ramping"


def t_home():
    d, ms = get("/home")
    assert d["stats"]["books"] > 30000 and d["stats"]["pages"] > 13_000_000, d["stats"]
    return f"{ms:.0f} ms"


def t_search(query, min_hits, max_engine_ms, **kw):
    def run():
        d, ms = get(q(query, **kw))
        n = d["counts"]["segments"]
        assert n >= min_hits, f"hasil {n} < {min_hits}"
        assert d["index_docs"] >= 13_000_000, f"indeks belum lengkap: {d['index_docs']}"
        h = d["hits"][0]
        assert h["book"]["title"] and h["snippet"]["fragments"], "hit tanpa judul/cuplikan"
        assert any(f.get("hl") for f in h["snippet"]["fragments"]) or h["cross_page"], "cuplikan tanpa sorotan"
        assert d["took"]["engine_ms"] <= max_engine_ms, f"mesin {d['took']['engine_ms']:.0f} ms > {max_engine_ms}"
        return f"{n} hasil, mesin {d['took']['engine_ms']:.0f} ms, total {ms:.0f} ms"
    return run


def t_modes():
    """Indeks diperluas: ketiga mode tambahan berfungsi. Indeks ramping: ditolak dengan pesan jelas."""
    if "exact" not in get("/settings")[0]["source"]["modes"]:
        for m in ("exact", "stem", "root"):
            d, _ = get(q("الصلاة", mode=m), expect=400)
            assert "mode Normal" in d["error"]["message"]
        return "ditolak (indeks ramping)"
    # "الْعِلْمُ" berharakat jauh lebih jarang daripada tanpa harakat; stem dan akar makin luas.
    n = {m: get(q("الْعِلْمُ", mode=m))[0]["counts"]["segments"] for m in ("exact", "normalized", "stem", "root")}
    assert 0 < n["exact"] < n["normalized"] < n["stem"] < n["root"], n
    return ", ".join(f"{m} {c}" for m, c in n.items())


def t_reader():
    d, _ = get(q('"تداخل النيات"'))
    h = d["hits"][0]
    page, ms = get(f"/pages/{h['page_id']}?q=" + urllib.parse.quote('"تداخل النيات"'))
    assert page["text"] and page["highlight"]["count"] >= 1
    assert page["book"]["id"] == h["book"]["id"] and page["nav"]["total"] > 0
    toc, _ = get(f"/editions/{page['book']['id']}/toc")
    assert isinstance(toc, list)
    look, _ = get(f"/editions/{page['book']['id']}/page?seq={page['seq']}")
    assert look["id"] == page["id"], "lookup seq tidak kembali ke halaman yang sama"
    return f"pembaca {ms:.0f} ms, {len(toc)} entri daftar isi"


def t_catalog():
    b, _ = get("/books?size=5")
    assert b["total"] > 30000 and len(b["items"]) == 5
    a, _ = get("/authors?size=5")
    assert a["total"] > 1000
    c, _ = get("/categories")
    # Kategori tanpa kitab disembunyikan; yang tampil semuanya berisi kitab.
    assert len(c) > 70 and all(x["books"] > 0 for x in c), f"{len(c)} kategori"
    s, _ = get("/suggest?q=" + urllib.parse.quote("صحيح"))
    assert s["books"], "saran judul kosong"
    get("/books/999999999", expect=404)
    get("/pages/999999999", expect=404)


def t_source_unchanged():
    if stat_before is None:
        return "berkas sumber tidak ditemukan di mesin ini, dilewati"
    after = os.stat(SRC)
    assert (after.st_size, after.st_mtime_ns) == (stat_before.st_size, stat_before.st_mtime_ns), "berkas sumber berubah!"
    return f"{after.st_size / 1e9:.1f} GB, waktu modifikasi tetap"


print(f"Uji asap koleksi Syamilah \u2192 {BASE}")
check("pengaturan: sumber baca-saja, daftar mode", t_settings)
check("beranda & statistik", t_home)
check("frasa langka", t_search('"تداخل النيات"', 1, 300))
check("kata umum", t_search("الصلاة", 500_000, 1500))
check("NEAR", t_search("الصلاة NEAR/5 النية", 100, 500))
check("Boolean", t_search("الطهارة AND (الوضوء OR الغسل)", 1000, 500))
check("pelipatan alif", t_search("اسلام", 1000, 500, fold="alif"))
check("akhiran (kamus terbalik)", t_search("*لاتين", 1000, 1500))
check("mode harakat persis, stem, akar", t_modes)
check("pembaca, daftar isi, lookup halaman", t_reader)
check("katalog, saran, 404", t_catalog)
check("berkas sumber tidak berubah", t_source_unchanged)
print("SEMUA LOLOS" if failures == 0 else f"{failures} KEGAGALAN")
sys.exit(1 if failures else 0)
