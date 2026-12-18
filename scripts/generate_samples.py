#!/usr/bin/env python3
"""Pembuat dataset contoh MAKTAB (SINTETIS, hanya untuk pengembangan/uji).

Seluruh teks di sini disusun khusus untuk pengujian: bukan kutipan dari
kitab yang dilindungi hak cipta dan BUKAN sumber rujukan keagamaan.
Nama tokoh historis dipakai hanya sebagai metadata contoh.

Pemakaian:
    python scripts/generate_samples.py samples/
    python scripts/generate_samples.py --bench 200000 bench/data/   # data benchmark besar
"""
import json
import os
import random
import sys

AR_DIGITS = "٠١٢٣٤٥٦٧٨٩"


def ar_num(n: int) -> str:
    return "".join(AR_DIGITS[int(d)] for d in str(n))


def write_jsonl(path, meta, pages):
    with open(path, "w", encoding="utf-8") as f:
        f.write(json.dumps({"type": "metadata", **meta}, ensure_ascii=False) + "\n")
        for p in pages:
            f.write(json.dumps({"type": "page", **p}, ensure_ascii=False) + "\n")


# ---------------------------------------------------------------------------
# 1. Kitab fikih sintetis berharakat, dua edisi (penomoran berbeda)
# ---------------------------------------------------------------------------
FIQH_PAGES = [
    ("كِتَابُ الطَّهَارَةِ", 1, [
        "بِسْمِ اللَّهِ الرَّحْمَٰنِ الرَّحِيمِ. الْحَمْدُ لِلَّهِ رَبِّ الْعَالَمِينَ.",
        "بَابُ الْمِيَاهِ: الْمَاءُ الطَّهُورُ هُوَ الْبَاقِي عَلَى أَصْلِ خِلْقَتِهِ، وَهُوَ الَّذِي تَصِحُّ بِهِ الطَّهَارَةُ.",
        "قَالَ الْإِمَامُ النَّوَوِيُّ: وَالْمَاءُ الْمُسْتَعْمَلُ فِي فَرْضِ الطَّهَارَةِ طَاهِرٌ غَيْرُ مُطَهِّرٍ عَلَى الصَّحِيحِ.",
    ], ["(١) انْظُرْ تَفْصِيلَ الْمَسْأَلَةِ فِي بَابِ الْمِيَاهِ مِنْ كُتُبِ الْمَذْهَبِ."]),
    (None, 1, [
        "فَصْلٌ فِي الْوُضُوءِ: وَفُرُوضُ الْوُضُوءِ سِتَّةٌ: النِّيَّةُ، وَغَسْلُ الْوَجْهِ، وَغَسْلُ الْيَدَيْنِ إِلَى الْمِرْفَقَيْنِ.",
        "وَالنِّيَّةُ شَرْطٌ فِي صِحَّةِ الصَّلَاةِ وَالْوُضُوءِ عِنْدَ الْجُمْهُورِ، وَمَحَلُّهَا الْقَلْبُ.",
        "مَسْأَلَةٌ فِي تَدَاخُلِ النِّيَّاتِ: إِذَا نَوَى الْغُسْلَ لِلْجُمُعَةِ وَالْجَنَابَةِ مَعًا أَجْزَأَهُ عَلَى الصَّحِيحِ مِنَ الْمَذْهَبِ،",
    ], []),
    ("كِتَابُ الصَّلَاةِ", 1, [
        "وَتَدَاخُلُ النِّيَّاتِ يَقَعُ فِي الْعِبَادَاتِ الْمُتَجَانِسَةِ دُونَ غَيْرِهَا.",
        "بَابُ مَوَاقِيتِ الصَّلَاةِ: الصَّلَاةُ عِمَادُ الدِّينِ، وَهِيَ خَمْسُ صَلَوَاتٍ فِي الْيَوْمِ وَاللَّيْلَةِ.",
        "وَتُسْتَحَبُّ صَلَاةُ الْحَاجَةِ رَكْعَتَانِ، يَدْعُو بَعْدَهُمَا بِمَا يُرِيدُ.",
    ], ["(١) وَرَدَ فِي صَلَاةِ الْحَاجَةِ أَحَادِيثُ تُكُلِّمَ فِي أَسَانِيدِهَا."]),
    (None, 2, [
        "فَصْلٌ فِي الْجَمْعِ بَيْنَ الصَّلَاتَيْنِ: يَجُوزُ الْجَمْعُ بَيْنَ الصَّلَاتَيْنِ فِي السَّفَرِ الطَّوِيلِ تَقْدِيمًا وَتَأْخِيرًا.",
        "وَأَمَّا الْجَمْعُ بِالْمَطَرِ فَيَجُوزُ تَقْدِيمًا لَا تَأْخِيرًا عَلَى الصَّحِيحِ.",
        "وَصَلَاةُ الْجُمُعَةِ فَرْضُ عَيْنٍ عَلَى كُلِّ مُكَلَّفٍ حُرٍّ ذَكَرٍ مُقِيمٍ.",
    ], []),
    ("كِتَابُ الْبُيُوعِ", 1, [
        "الْبَيْعُ مَشْرُوعٌ بِالْكِتَابِ وَالسُّنَّةِ وَالْإِجْمَاعِ، وَالتِّجَارَةُ مِنْ أَطْيَبِ الْمَكَاسِبِ.",
        "مَسْأَلَةٌ: بَيْعُ الْعِينَةِ أَنْ يَبِيعَ سِلْعَةً بِثَمَنٍ مُؤَجَّلٍ ثُمَّ يَشْتَرِيَهَا بِأَقَلَّ مِنْهُ نَقْدًا.",
        "وَبَيْعُ الْعِينَةِ مَكْرُوهٌ عِنْدَ بَعْضِهِمْ، وَمَمْنُوعٌ عِنْدَ آخَرِينَ سَدًّا لِلذَّرِيعَةِ.",
    ], ["(١) هَذَا النَّصُّ مِثَالٌ تَجْرِيبِيٌّ لِأَغْرَاضِ الِاخْتِبَارِ وَلَيْسَ مَرْجِعًا فِقْهِيًّا."]),
    (None, 2, [
        "بَابُ الزَّكَاةِ: الزَّكَاةُ رُكْنٌ مِنْ أَرْكَانِ الْإِسْلَامِ، تَجِبُ فِي الْمَالِ إِذَا بَلَغَ النِّصَابَ وَحَالَ عَلَيْهِ الْحَوْلُ.",
        "قَالَ الْإِمَامُ النَّوَوِيُّ: وَلَا زَكَاةَ فِي مَالِ الْمُكَاتَبِ، وَالْكِتَابَةُ عَقْدٌ بَيْنَ السَّيِّدِ وَعَبْدِهِ.",
        "وَالْعِلْمُ وَالتَّعْلِيمُ مِنْ أَفْضَلِ الْقُرُبَاتِ، وَطَلَبُ الْعِلْمِ فَرِيضَةٌ.",
    ], []),
]


def fiqh_book(out):
    meta = {
        "title": "المختصر التجريبي في الفقه",
        "alt_titles": ["Al-Mukhtashar at-Tajribi"],
        "transliteration": "al-mukhtashar at-tajribi fil fiqh",
        "authors": ["مؤلف تجريبي"],
        "author_death_h": 676,
        "language": "ar",
        "category": "الفقه",
        "madhhab": "shafii",
        "description": "Kitab fikih SINTETIS untuk pengujian MAKTAB (bukan rujukan).",
        "edition_label": "Edisi uji A, Dar at-Tajribah, 1420 H",
        "publisher": "دار التجربة",
        "place": "القاهرة",
        "year_h": 1420,
        "year_ce": 1999,
        "muhaqqiq": ["محقق تجريبي"],
        "status": "published",
        "digital_source": "Sintetis (generate_samples.py)",
        "rights": "Domain publik / data uji",
    }
    pages = []
    # Halaman pendahuluan berlabel huruf (penomoran nonnumerik)
    pages.append({"volume": 1, "label": "أ", "text": "مُقَدِّمَةُ الْمُحَقِّقِ: هَذِهِ نُسْخَةٌ تَجْرِيبِيَّةٌ أُعِدَّتْ لِاخْتِبَارِ مُحَرِّكِ الْبَحْثِ.", "headings": [{"level": 1, "title": "مقدمة المحقق"}]})
    pages.append({"volume": 1, "label": "ب", "text": "وَقَدْ رَاعَيْنَا فِيهَا الْحَرَكَاتِ وَالْهَوَامِشَ وَتَرْقِيمَ الصَّفَحَاتِ."})
    counters = {1: 0, 2: 0}
    for head, vol, paras, notes in FIQH_PAGES:
        counters[vol] += 1  # penomoran cetak diulang dari 1 pada setiap jilid
        page = {
            "volume": vol,
            "label": ar_num(counters[vol]),
            "text": "\n".join(paras),
            "footnotes": [{"marker": f"({ar_num(i + 1)})", "text": t.split(") ", 1)[-1]} for i, t in enumerate(notes)],
        }
        if head:
            page["headings"] = [{"level": 1, "title": head}]
        pages.append(page)
    write_jsonl(os.path.join(out, "01-mukhtashar-edisi-a.jsonl"), meta, pages)

    # Edisi B: penerbit & penomoran berbeda, tanpa harakat sebagian
    meta_b = dict(meta, edition_label="Edisi uji B, Maktabah al-Ikhtibar, 2005", publisher="مكتبة الاختبار", year_h=1426, year_ce=2005, muhaqqiq=["محقق آخر"])
    pages_b = []
    for i, (head, vol, paras, notes) in enumerate(FIQH_PAGES):
        txt = "\n".join(paras)
        if i % 2 == 1:
            txt = "".join(c for c in txt if not ("ً" <= c <= "ٟ" or c == "ٰ"))
        page = {"volume": 1, "label": str(101 + i), "text": txt}
        if head:
            page["headings"] = [{"level": 1, "title": head}]
        pages_b.append(page)
    write_jsonl(os.path.join(out, "02-mukhtashar-edisi-b.jsonl"), meta_b, pages_b)


# ---------------------------------------------------------------------------
# 2. Buku berbahasa Indonesia
# ---------------------------------------------------------------------------
ID_PARAS = [
    "Pendidikan Islam multikultural adalah pendekatan pendidikan yang menghargai keragaman budaya, bahasa, dan latar belakang peserta didik.",
    "Dalam perspektif pendidikan Islam, nilai toleransi (tasamuh) dan keadilan ('adl) menjadi fondasi pembelajaran di kelas yang beragam.",
    "Konsep pendidikan multikultural menuntut guru merancang kurikulum yang inklusif serta menghindari prasangka terhadap kelompok tertentu.",
    "Pesantren memiliki tradisi panjang dalam mengkaji kitab kuning, termasuk kajian hukum transaksi (fiqh muamalah) dan zakat.",
    "Hukum transaksi modern seperti jual beli daring perlu dikaji dengan kaidah fikih, misalnya larangan gharar dan riba.",
    "Zakat profesi menjadi topik bahtsul masail yang sering dibahas karena berkaitan dengan nisab dan haul.",
    "Penelitian ini menggunakan metode kualitatif dengan studi kepustakaan terhadap literatur pendidikan Islam klasik dan kontemporer.",
    "Kesimpulannya, pendidikan Islam multikultural dapat memperkuat kohesi sosial apabila diterapkan secara konsisten.",
]


def indonesian_book(out):
    meta = {
        "title": "Pendidikan Islam Multikultural: Sebuah Pengantar (Contoh)",
        "authors": ["Penulis Contoh"],
        "language": "id",
        "category": "Pendidikan",
        "description": "Buku SINTETIS berbahasa Indonesia untuk pengujian.",
        "publisher": "Penerbit Uji",
        "place": "Yogyakarta",
        "year_ce": 2021,
        "status": "published",
    }
    pages = []
    for i in range(0, len(ID_PARAS), 2):
        pages.append({"volume": 1, "label": str(i // 2 + 1), "text": "\n".join(ID_PARAS[i:i + 2]),
                      "headings": [{"level": 1, "title": f"Bab {i // 2 + 1}"}] if i % 4 == 0 else []})
    write_jsonl(os.path.join(out, "03-pendidikan-islam-multikultural.jsonl"), meta, pages)


# ---------------------------------------------------------------------------
# 3. Teks bertanda (TXT) dengan matan/syarah, tanpa harakat
# ---------------------------------------------------------------------------
SHARH_TXT = """# متن تجريبي مع شرحه
[ص: ١]
[[matn]]
قال المصنف: والنية في جميع العبادات واجبة.
[[sharh]]
أقول: النية لغة القصد، وشرعا قصد الشيء مقترنا بفعله، وهي شرط في صحة الصلاة.
_____
(١) هذا شرح تجريبي لأغراض الاختبار.
[ص: ٢]
[[matn]]
قال المصنف: والإسلام والإيمان متلازمان.
[[sharh]]
أقول: قال الامام أحمد: الإيمان قول وعمل، والإسلام الاستسلام لله.
## فصل في الطهارة
[ص: ٣]
[[matn]]
قال المصنف: ولا تصح الصلاة إلا بطهارة.
[[sharh]]
أقول: الطهارة بالماء شرط، والوضوء من الطهارة، والتيمم بدل عند العجز.
"""


def sharh_book(out):
    with open(os.path.join(out, "04-matn-wa-sharh.txt"), "w", encoding="utf-8") as f:
        f.write(SHARH_TXT)
    with open(os.path.join(out, "04-matn-wa-sharh.meta.json"), "w", encoding="utf-8") as f:
        json.dump({"title": "شرح المتن التجريبي", "authors": ["شارح تجريبي"], "language": "ar", "category": "الفقه",
                   "status": "published", "description": "Matan + syarah SINTETIS (uji lapisan teks)."}, f, ensure_ascii=False)


# ---------------------------------------------------------------------------
# 4. Bahtsul Masail (campuran Indonesia–Arab) dalam format CSV
# ---------------------------------------------------------------------------
def bahtsul_masail(out):
    rows = [
        ("1", "1", "Deskripsi masalah: Bagaimana hukum jual beli dengan sistem pre-order?\nJawaban: Hukumnya sah apabila memenuhi syarat salam. Dalil: «السلم جائز في كل ما يضبط بالصفة».", "Keputusan Komisi A", ""),
        ("1", "2", "Deskripsi masalah: Hukum zakat atas penghasilan pegawai.\nJawaban: Wajib apabila mencapai nisab menurut pendapat yang menyamakannya dengan zakat mal. قال في المهذب: والزكاة تجب في المال النامي.", "Keputusan Komisi B", "(1) Rujukan bersifat contoh."),
        ("1", "3", "Deskripsi masalah: Hukum menjamak shalat karena macet panjang.\nJawaban: Terdapat khilaf; sebagian membolehkan الجمع بين الصلاتين للحاجة tanpa menjadikannya kebiasaan.", "Keputusan Komisi C", ""),
    ]
    import csv
    with open(os.path.join(out, "05-bahtsul-masail.csv"), "w", encoding="utf-8", newline="") as f:
        w = csv.writer(f)
        w.writerow(["volume", "page", "text", "heading", "footnotes"])
        w.writerows(rows)
    with open(os.path.join(out, "05-bahtsul-masail.meta.json"), "w", encoding="utf-8") as f:
        json.dump({"title": "Himpunan Keputusan Bahtsul Masail (Contoh)", "authors": ["Lembaga Contoh"], "language": "id",
                   "category": "Bahtsul Masail", "status": "published", "description": "Data uji SINTETIS."}, f, ensure_ascii=False)


# ---------------------------------------------------------------------------
# 5. Artikel berbahasa Inggris (HTML)
# ---------------------------------------------------------------------------
EN_HTML = """<!doctype html><html><head><title>t</title><script>alert('x')</script></head><body>
<h1>Islamic Commercial Law: A Short Sample Article</h1>
<p>Islamic commercial law regulates contracts such as sale (bay'), lease (ijarah), and partnership.</p>
<p>The prohibition of riba and gharar shapes modern Islamic finance products.</p>
<hr class="page"/>
<h2>Zakat and Public Finance</h2>
<p>Zakat is an obligatory alms on wealth that reaches the nisab threshold after one lunar year.</p>
<p>Scholars discuss whether salaries should be treated like trade income for zakat purposes.</p>
</body></html>"""


def english_article(out):
    with open(os.path.join(out, "06-islamic-commercial-law.html"), "w", encoding="utf-8") as f:
        f.write(EN_HTML)
    with open(os.path.join(out, "06-islamic-commercial-law.meta.json"), "w", encoding="utf-8") as f:
        json.dump({"title": "Islamic Commercial Law: A Short Sample Article", "authors": ["Sample Author"], "language": "en",
                   "category": "Artikel Ilmiah", "status": "published"}, f, ensure_ascii=False)


# ---------------------------------------------------------------------------
# Data benchmark besar (kosakata Arab, distribusi Zipf)
# ---------------------------------------------------------------------------
VOCAB = ("الصلاة الزكاة الصوم الحج الطهارة الوضوء الغسل التيمم النية البيع الشراء الربا العينة السلم الإجارة الشركة المضاربة "
         "الرهن الضمان الكفالة الوكالة الهبة الوقف الوصية الميراث النكاح الطلاق الخلع العدة الرضاع النفقة الحضانة الجنايات "
         "القصاص الدية الحدود الزنا السرقة القذف الشرب الردة الجهاد الأيمان النذور القضاء الشهادات الإقرار الدعوى العتق "
         "قال الإمام الشافعي مالك أحمد أبو حنيفة النووي الرافعي الغزالي ابن قدامة في على من إلى عن مع بعد قبل عند هذا ذلك "
         "التي الذي وهو وهي أن إن لا لم ما إلا ثم أو بل قد كان يكون يجوز يجب يستحب يكره يحرم الصحيح الأصح المذهب الأظهر "
         "المشهور الراجح القول الوجه الأول الثاني الثالث مسألة فصل باب كتاب فرع تنبيه فائدة العلم التعليم المتعلم الكتاب "
         "السنة الإجماع القياس الحديث الآية الدليل الحكم الشرط الركن السبب المانع الواجب المندوب المباح الحرام المكروه "
         "الماء التراب المسجد الإمام المأموم الجماعة الجمعة العيد الكسوف الاستسقاء الجنازة الميت الكفن القبر السفر المطر").split()


def bench(n_pages: int, out: str):
    rnd = random.Random(42)
    weights = [1 / (i + 1) ** 1.05 for i in range(len(VOCAB))]
    per_book = 2000
    books = (n_pages + per_book - 1) // per_book
    for b in range(books):
        path = os.path.join(out, f"bench-{b:04d}.jsonl")
        meta = {"title": f"كتاب الاختبار رقم {b + 1}", "authors": [f"مؤلف الاختبار {b % 50 + 1}"], "author_death_h": 300 + (b * 7) % 1100,
                "language": "ar", "category": ["الفقه", "الحديث", "التفسير", "العقيدة", "أصول الفقه"][b % 5], "status": "published"}
        with open(path, "w", encoding="utf-8") as f:
            f.write(json.dumps({"type": "metadata", **meta}, ensure_ascii=False) + "\n")
            for p in range(min(per_book, n_pages - b * per_book)):
                words = rnd.choices(VOCAB, weights=weights, k=rnd.randint(220, 320))
                text = " ".join(words)
                f.write(json.dumps({"type": "page", "volume": p // 500 + 1, "label": str(p % 500 + 1), "text": text}, ensure_ascii=False) + "\n")
    print(f"{n_pages} halaman benchmark dalam {books} berkas di {out}")


def main():
    args = sys.argv[1:]
    if args and args[0] == "--bench":
        n = int(args[1])
        out = args[2] if len(args) > 2 else "bench/data"
        os.makedirs(out, exist_ok=True)
        bench(n, out)
        return
    out = args[0] if args else "samples"
    os.makedirs(out, exist_ok=True)
    fiqh_book(out)
    indonesian_book(out)
    sharh_book(out)
    bahtsul_masail(out)
    english_article(out)
    print(f"Dataset contoh ditulis ke {out}")


if __name__ == "__main__":
    main()
