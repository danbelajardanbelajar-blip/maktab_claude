#!/usr/bin/env python3
"""Uji asap (smoke test) API pencarian MAKTAB terhadap dataset contoh.

Pemakaian:  python scripts/smoke_api.py [http://127.0.0.1:8080]
Keluar dengan kode 1 bila ada ekspektasi yang gagal.
"""
import json
import sys
import urllib.parse
import urllib.request

BASE = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8080"


def search(q, **params):
    params = {"q": q, **params}
    url = f"{BASE}/api/search?{urllib.parse.urlencode(params)}"
    try:
        with urllib.request.urlopen(url) as r:
            return json.load(r)
    except urllib.error.HTTPError as e:
        return json.load(e)


def show(q, d):
    if "error" in d:
        print(f"  ✗ {q}: ERROR {d['error']['message']}")
        return
    c = d["counts"]
    t = d["took"]
    print(f"  {q:38} seg={c['segments']:<3} hal={c['pages']:<3} buku={c['books']:<2} mesin={t['engine_ms']:.2f}ms total={t['total_ms']:.1f}ms")
    for h in d["hits"][:2]:
        frags = (h.get("snippet") or {}).get("fragments", [])
        s = "".join(f"⟦{f['text']}⟧" if f.get("hl") else f["text"] for f in frags).replace("\n", " ")
        print(f"      ↳ {h['book']['title'][:28]} | {h['edition']['label'][:22]} | jilid {h['volume']['number']} hlm {h['page']['label']} | {s[:100]}")


# (query, params, ekspektasi minimal jumlah segmen, ekspektasi maksimal)
CASES = [
    ("الصلاة", {}, 4, None),
    ("الصَّلَاةُ", {}, 4, None),
    ("الصَّلَاةُ", {"mode": "exact"}, 1, None),
    ("الصلاة", {"mode": "exact"}, 1, None),
    ('"صلاة الحاجة"', {}, 2, 2),
    ('"تداخل النيات"', {}, 1, 2),
    ('"الجمع بين الصلاتين"', {}, 2, 3),
    ("بيع العينة", {}, 2, None),
    ('"على الصحيح"', {}, 2, None),
    ('"قال الإمام النووي"', {}, 2, None),
    ("pendidikan Islam", {}, 2, None),
    ('"pendidikan multikultural"', {}, 1, 1),
    ("الصلاة AND النية", {}, 1, None),
    ("البيع OR التجارة", {}, 1, None),
    ("الصلاة NOT الجمعة", {}, 1, None),
    ("(الطهارة OR الوضوء) AND الماء", {}, 1, None),
    ("شرط NEAR/3 الصلاة", {}, 2, None),
    ("النية NEAR/3 الصلاة", {}, 0, 0),  # "والنية" berklitik → tidak cocok tanpa opsi klitik
    ("النية NEAR/3 الصلاة", {"clitics": "1"}, 1, None),
    ("العل*", {}, 1, None),
    ("*تعليم", {}, 1, None),
    ("الإمام", {"fold": "alif"}, 2, None),
    ("الماء", {"clitics": "1"}, 2, None),
    ("كتب", {"mode": "root"}, 1, None),
    ("pendidkan", {"fuzzy": "1"}, 1, None),
    ("النية", {"layers": "sharh"}, 1, None),
    ("zakat", {}, 1, None),
    ('"tidak ada frasa seperti ini"', {}, 0, 0),
]


def main():
    failures = 0
    print(f"Smoke test API: {BASE}")
    for q, params, lo, hi in CASES:
        d = search(q, **params)
        label = q + (" " + json.dumps(params, ensure_ascii=False) if params else "")
        show(label, d)
        n = d.get("counts", {}).get("segments", -1)
        if n < lo or (hi is not None and n > hi):
            print(f"  ✗ ekspektasi {lo}..{hi}, didapat {n}")
            failures += 1
    # Validasi query yang salah
    bad = search("(الصلاة")
    if bad.get("error", {}).get("code") != "invalid_query":
        print("  ✗ query rusak tidak ditolak")
        failures += 1
    else:
        print(f"  ✓ query rusak ditolak: {bad['error']['message']}")
    print("GAGAL" if failures else "SEMUA LOLOS", f"({failures} kegagalan)")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
