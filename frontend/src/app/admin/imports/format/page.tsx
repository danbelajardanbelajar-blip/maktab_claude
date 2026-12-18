import { PageTitle } from "@/components/ui";

const TXT = `# كتاب الطهارة            ← judul (Markdown #..######) atau [[h2:Judul]]
[[volume:1]]                ← jilid; juga [ج: ١]
[ص: ١]                      ← halaman; juga [[page:12]], --- page 12 ---, form feed
نص الصفحة الأولى…
_____                       ← pemisah catatan kaki (≥5 garis bawah)
(١) نص الحاشية الأولى
(٢) نص الحاشية الثانية
[[matn]]  [[sharh]]  [[hashiya]]   ← lapisan teks (opsional)`;

const JSONL = `{"type":"metadata","title":"…","authors":["…"],"language":"ar","category":"الفقه","publisher":"…","year_h":1420,"status":"draft"}
{"type":"page","volume":1,"label":"١","text":"…","footnotes":[{"marker":"(١)","text":"…"}],"headings":[{"level":1,"title":"…"}]}`;

export default function ImportFormats() {
  return (
    <div className="max-w-4xl space-y-6">
      <PageTitle title="Format import" subtitle="Rincian lengkap ada di docs/IMPORT.md." />
      <section>
        <h2 className="mb-2 font-semibold">Teks bertanda (TXT, Markdown; juga hasil konversi HTML/XML/DOCX/EPUB/PDF)</h2>
        <pre dir="auto" className="overflow-x-auto rounded-xl border border-border bg-surface p-4 text-sm">{TXT}</pre>
        <p className="mt-2 text-sm text-muted">Tanpa penanda halaman, teks dipecah menjadi halaman digital ±350 kata (tanpa nomor cetak) dan diberi peringatan.</p>
      </section>
      <section>
        <h2 className="mb-2 font-semibold">JSONL / JSON</h2>
        <pre dir="auto" className="overflow-x-auto rounded-xl border border-border bg-surface p-4 text-sm">{JSONL}</pre>
        <p className="mt-2 text-sm text-muted">JSON: {"{ \"metadata\": {...}, \"volumes\": [{\"number\":1, \"pages\":[...]}] }"}. Ekspor JSONL dari MAKTAB dapat diimpor kembali (round-trip).</p>
      </section>
      <section className="space-y-1 text-sm text-muted">
        <h2 className="mb-2 font-semibold text-text">Format lain</h2>
        <p><b className="text-text">CSV/TSV</b>: header wajib; kolom text, volume, page, heading, heading_level, footnotes.</p>
        <p><b className="text-text">HTML/EPUB</b>: tag dibuang (tidak pernah dirender); h1–h6 → bab; epub:type=&quot;pagebreak&quot; → halaman.</p>
        <p><b className="text-text">XML/TEI</b>: &lt;pb n=&quot;…&quot;/&gt;, &lt;head&gt;, &lt;note&gt;. DOCTYPE/ENTITY ditolak (aman XXE).</p>
        <p><b className="text-text">DOCX</b>: gaya Heading N → bab; page break → halaman; footnotes.xml → catatan kaki.</p>
        <p><b className="text-text">PDF berbasis teks</b>: memakai pdftotext (poppler) di server; PDF hasil pindai memerlukan OCR terpisah dan tidak dianggap terverifikasi.</p>
        <p><b className="text-text">SQLite</b>: dibuka hanya-baca; isi pemetaan tabel/kolom di wizard.</p>
      </section>
    </div>
  );
}
