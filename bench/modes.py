"""Latensi pencarian tanpa cache per mode pada koleksi Syamilah (p50/maks, ms).

Pemakaian: python bench/modes.py [base]. Jalankan saat mesin tidak sibuk.
"""

import json
import statistics
import sys
import time
import urllib.parse
import urllib.request

sys.stdout.reconfigure(encoding="utf-8")
BASE = (sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8180").rstrip("/") + "/api"
QUERIES = {"kata umum": "الصلاة", "kata sangat umum": "قال", "kata berharakat": "الْعِلْمُ", "dua kata": "بيع العينة", "frasa umum": '"إنما الأعمال بالنيات"'}
REPS = 10
nonce = int(time.time()) % 40

print(f"{'query':<18}{'mode':<12}{'hasil':>9}{'mesin p50':>11}{'total p50':>11}{'maks':>7}")
for name, q in QUERIES.items():
    for mode in ("exact", "normalized", "stem", "root"):
        engine, total = [], []
        for i in range(REPS):
            # ukuran halaman berbeda → lewati cache hasil
            url = BASE + "/search?" + urllib.parse.urlencode({"q": q, "mode": mode, "size": 20 + nonce + i})
            t = time.perf_counter()
            with urllib.request.urlopen(url, timeout=60) as r:
                d = json.load(r)
            ms = (time.perf_counter() - t) * 1000
            total.append(ms)
            engine.append(d["took"]["engine_ms"])
            assert not d["took"].get("cache"), "hasil dari cache"
            time.sleep(max(0.0, 0.27 - ms / 1000))  # batas laju 240/menit
        print(f"{name:<18}{mode:<12}{d['counts']['segments']:>9}{statistics.median(engine):>11.0f}{statistics.median(total):>11.0f}{max(total):>7.0f}", flush=True)
