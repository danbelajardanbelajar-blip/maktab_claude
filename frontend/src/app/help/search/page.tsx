import type { Metadata } from "next";
import Link from "next/link";
import { PageTitle } from "@/components/ui";

export const metadata: Metadata = { title: "Panduan sintaks pencarian" };

const ROWS: [string, string, string][] = [
  ["Kata biasa", "zakat  الطهارة", "Semua kata harus ada (AND implisit), di mana pun dalam halaman."],
  ["Frasa persis", '"تداخل النيات"', "Kata berurutan dan berdampingan. Tanda kutip «…» juga diterima."],
  ["Frasa longgar", '"صلاة الحاجة"~2', "Frasa dengan toleransi hingga 2 posisi (urutan longgar)."],
  ["AND", "الصلاة AND النية", "Keduanya harus ada. Juga: & atau DAN."],
  ["OR", "البيع OR التجارة", "Salah satu. Juga: | atau ATAU."],
  ["NOT / pengecualian", "الصلاة NOT الجمعة   zakat -fitrah", "Kecualikan halaman yang memuat kata. Juga: TANPA."],
  ["Tanda kurung", "(الطهارة OR الوضوء) AND الماء", "Kelompokkan operator (maksimal 8 tingkat)."],
  ["Kedekatan (tak berurutan)", "الصلاة NEAR/5 النية", "Kedua kata terpisah paling banyak 5 kata, urutan bebas. NEAR tanpa angka = 5."],
  ["Kedekatan (berurutan)", "النية ONEAR/3 الصلاة", "Kata pertama harus mendahului kata kedua, paling banyak 3 kata di antaranya."],
  ["Awalan", "علم*", "Kata yang diawali علم (minimal 2 huruf)."],
  ["Akhiran", "*التعليم", "Kata yang diakhiri التعليم (memakai indeks kata terbalik)."],
  ["Bagian kata", "*فقه*", "Kata yang memuat فقه (minimal 3 huruf; lebih lambat)."],
  ["Salah ketik", "pendidkan~", "Toleransi 1–2 huruf untuk kata ini saja."],
];

export default function HelpPage() {
  return (
    <div className="mx-auto max-w-4xl px-4 py-8 md:px-6">
      <PageTitle title="Panduan sintaks pencarian" subtitle="Semua operator dapat digabung. Operator ditulis dengan huruf kapital." />
      <div className="overflow-x-auto rounded-xl border border-border">
        <table className="w-full text-sm">
          <thead className="bg-surface-2 text-left">
            <tr><th className="p-3">Fitur</th><th className="p-3">Contoh</th><th className="p-3">Arti</th></tr>
          </thead>
          <tbody>
            {ROWS.map(([f, ex, d]) => (
              <tr key={f} className="border-t border-border align-top">
                <td className="p-3 font-medium">{f}</td>
                <td className="p-3"><Link href={`/search?q=${encodeURIComponent(ex.split("   ")[0])}`} dir="auto" className="ar-tight whitespace-nowrap text-brand hover:underline">{ex}</Link></td>
                <td className="p-3 text-muted">{d}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <section className="mt-8 space-y-3 text-sm leading-relaxed">
        <h2 className="text-lg font-semibold">Mode pencocokan bahasa Arab</h2>
        <ul className="list-disc space-y-1 ps-5 text-muted">
          <li><b className="text-text">Tanpa harakat</b> (bawaan): الصلاة menemukan الصَّلَاةُ dan sebaliknya. Tatwil diabaikan. Bentuk huruf (أ/ا, ى/ي, ة/ه) <i>tidak</i> disamakan kecuali Anda mengaktifkannya.</li>
          <li><b className="text-text">Persis</b>: harakat dan bentuk huruf harus sama dengan teks asli (urutan syaddah/harakat dinormalisasi secara Unicode).</li>
          <li><b className="text-text">Bentuk dasar</b>: membuang awalan/akhiran umum (light stemming). Meningkatkan cakupan, dapat mengurangi presisi.</li>
          <li><b className="text-text">Akar kata</b> (eksperimental): pencocokan pola wazan tanpa kamus; dapat keliru untuk kata berhuruf lemah.</li>
          <li><b className="text-text">Kata bersambung</b>: opsi untuk mencocokkan و ف ب ك ل yang menempel (والصلاة, بالصلاة, للصلاة).</li>
          <li>Kata umum seperti من، في، على، لا، إلا <b className="text-text">tidak pernah dibuang</b>, sehingga frasa seperti &quot;على الصحيح&quot; dicari utuh.</li>
        </ul>
        <h2 className="pt-4 text-lg font-semibold">Penghitungan</h2>
        <p className="text-muted">Unit indeks adalah <i>segmen</i> (satu halaman, atau satu lapisan matan/syarah pada halaman). Jumlah segmen dan buku dihitung eksak; jumlah kemunculan dihitung dari teks asli untuk hasil yang ditampilkan.</p>
      </section>
    </div>
  );
}
