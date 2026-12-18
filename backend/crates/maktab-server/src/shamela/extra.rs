//! Data tambahan dari basis data Syamilah (baca-saja): perawi hadis (`rowa`)
//! dan Al-Qur'an (`quran_surah`, `quran_ayah`).
//!
//! Datanya kecil (±15 ribu baris), jadi dimuat ke memori saat start dan diberi
//! indeks pencarian MAKTAB di memori (profil lengkap: normal, harakat persis,
//! stem, akar, frasa, Boolean, penyatuan huruf) dengan analyzer yang sama
//! seperti koleksi utama, sehingga highlight tetap pada teks asli.

use super::{Pool, int_of, text_of};
use maktab_search::{SearchEngine, SegmentDoc};
use std::collections::HashMap;

#[derive(Debug, Clone, serde::Serialize)]
pub struct Narrator {
    pub id: i64,
    pub name: String,
    pub kunya: String,
    pub nasab: String,
    /// Tingkatan menurut Ibnu Hajar (Taqrib).
    pub rank: String,
    /// Penilaian Adz-Dzahabi.
    pub dhahabi: String,
    pub birth: String,
    pub death: String,
    pub teachers: Vec<String>,
    pub students: Vec<String>,
    #[serde(skip)]
    pub label: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Surah {
    pub id: i64,
    pub name: String,
    pub ayahs: usize,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Ayah {
    pub id: i64,
    pub surah: i64,
    pub no: i64,
    pub text: String,
    pub page: Option<i64>,
}

pub struct Extra {
    pub narrators: Vec<Narrator>,
    pub narrator_idx: HashMap<i64, usize>,
    pub narrator_engine: Option<SearchEngine>,
    pub surahs: Vec<Surah>,
    pub ayahs: Vec<Ayah>,
    pub ayah_idx: HashMap<i64, usize>,
    pub quran_engine: Option<SearchEngine>,
}

impl Extra {
    pub fn narrator(&self, id: i64) -> Option<&Narrator> {
        self.narrator_idx.get(&id).map(|i| &self.narrators[*i])
    }
    pub fn ayah(&self, id: i64) -> Option<&Ayah> {
        self.ayah_idx.get(&id).map(|i| &self.ayahs[*i])
    }
    pub fn surah(&self, id: i64) -> Option<&Surah> {
        self.surahs.iter().find(|s| s.id == id)
    }
}

fn clean(s: String) -> String {
    let t = s.trim();
    if t == "F" || t == "لم يذكرها" { String::new() } else { t.to_owned() }
}

/// Daftar guru/murid berformat "A # # nama ( kode ) # nama …".
fn split_list(s: &str) -> Vec<String> {
    s.split('#')
        .map(|x| x.trim().trim_end_matches('.').trim())
        .filter(|x| !x.is_empty() && *x != "A" && *x != "B")
        .map(str::to_owned)
        .collect()
}

fn table_exists(c: &rusqlite::Connection, name: &str) -> rusqlite::Result<bool> {
    c.query_row("SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1", [name], |r| r.get::<_, i64>(0)).map(|n| n > 0)
}

pub fn load(pool: &Pool) -> anyhow::Result<Extra> {
    let (narrators, surahs, ayahs) = pool.with(|c| {
        let mut narrators = Vec::new();
        if table_exists(c, "rowa")? {
            let mut st = c.prepare("SELECT id, Name, A_kona, A_nasab, ROTBA, R_ZAHBI, birth, death, sheok, telmez, IsoName FROM rowa ORDER BY id")?;
            let mut rows = st.query([])?;
            while let Some(r) = rows.next()? {
                let name = {
                    let n = clean(text_of(r.get(1)?));
                    if n.is_empty() { clean(text_of(r.get(10)?)) } else { n }
                };
                narrators.push(Narrator {
                    id: int_of(r.get(0)?).unwrap_or(0),
                    label: maktab_text::normalize::normalize_label(&name),
                    name,
                    kunya: clean(text_of(r.get(2)?)),
                    nasab: clean(text_of(r.get(3)?)),
                    rank: clean(text_of(r.get(4)?)),
                    dhahabi: clean(text_of(r.get(5)?)),
                    birth: clean(text_of(r.get(6)?)),
                    death: clean(text_of(r.get(7)?)),
                    teachers: split_list(&text_of(r.get(8)?)),
                    students: split_list(&text_of(r.get(9)?)),
                });
            }
        }
        let mut surahs = Vec::new();
        let mut ayahs = Vec::new();
        if table_exists(c, "quran_surah")? && table_exists(c, "quran_ayah")? {
            let mut st = c.prepare("SELECT id, name FROM quran_surah ORDER BY id")?;
            let mut rows = st.query([])?;
            while let Some(r) = rows.next()? {
                surahs.push(Surah { id: int_of(r.get(0)?).unwrap_or(0), name: text_of(r.get(1)?).trim().to_owned(), ayahs: 0 });
            }
            let mut st = c.prepare("SELECT id, surah_id, ayah_no, text, page FROM quran_ayah ORDER BY surah_id, ayah_no")?;
            let mut rows = st.query([])?;
            while let Some(r) = rows.next()? {
                ayahs.push(Ayah {
                    id: int_of(r.get(0)?).unwrap_or(0),
                    surah: int_of(r.get(1)?).unwrap_or(0),
                    no: int_of(r.get(2)?).unwrap_or(0),
                    text: text_of(r.get(3)?),
                    page: int_of(r.get(4)?),
                });
            }
        }
        Ok((narrators, surahs, ayahs))
    })?;
    let mut surahs = surahs;
    for s in &mut surahs {
        s.ayahs = ayahs.iter().filter(|a| a.surah == s.id).count();
    }
    let narrator_engine = (!narrators.is_empty()).then(|| build_narrator_engine(&narrators)).transpose()?;
    let quran_engine = (!ayahs.is_empty()).then(|| build_quran_engine(&ayahs, &surahs)).transpose()?;
    Ok(Extra {
        narrator_idx: narrators.iter().enumerate().map(|(i, n)| (n.id, i)).collect(),
        narrators,
        narrator_engine,
        ayah_idx: ayahs.iter().enumerate().map(|(i, a)| (a.id, i)).collect(),
        surahs,
        ayahs,
        quran_engine,
    })
}

/// Badan teks perawi: nama, kunyah, nasab; "catatan kaki": guru & murid.
pub fn narrator_body(n: &Narrator) -> (String, String) {
    let body = [n.name.as_str(), n.kunya.as_str(), n.nasab.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join("\n");
    let foot = n.teachers.iter().chain(n.students.iter()).cloned().collect::<Vec<_>>().join("\n");
    (body, foot)
}

fn build_narrator_engine(list: &[Narrator]) -> anyhow::Result<SearchEngine> {
    let e = SearchEngine::in_memory()?;
    let docs: Vec<SegmentDoc> = list
        .iter()
        .map(|n| {
            let (body, foot) = narrator_body(n);
            SegmentDoc {
                seg_id: n.id as u64,
                page_id: n.id as u64,
                book_id: 1,
                edition_id: 1,
                page_seq: n.id as u64,
                title_sort: n.label.clone(),
                title_text: n.name.clone(),
                body,
                foot,
                ..Default::default()
            }
        })
        .collect();
    e.add(&docs)?;
    e.commit()?;
    Ok(e)
}

fn build_quran_engine(ayahs: &[Ayah], surahs: &[Surah]) -> anyhow::Result<SearchEngine> {
    let e = SearchEngine::in_memory()?;
    let names: HashMap<i64, &str> = surahs.iter().map(|s| (s.id, s.name.as_str())).collect();
    let docs: Vec<SegmentDoc> = ayahs
        .iter()
        .map(|a| SegmentDoc {
            seg_id: a.id as u64,
            page_id: a.id as u64,
            // book_id = nomor surah (filter & faset per surah), page_seq = urutan mushaf.
            book_id: a.surah as u64,
            edition_id: a.surah as u64,
            volume_no: a.surah as u64,
            page_seq: a.id as u64,
            title_sort: format!("{:03}", a.surah),
            title_text: names.get(&a.surah).copied().unwrap_or("").to_owned(),
            body: a.text.clone(),
            ..Default::default()
        })
        .collect();
    e.add(&docs)?;
    e.commit()?;
    Ok(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_teacher_lists() {
        let v = split_list(" A # # إسحاق بن يوسف الأزرق ( ت ) # جرير بن عبد الحميد ( ت ) # عبد الله بن المبارك ( خ ت س ) . ");
        assert_eq!(v, vec!["إسحاق بن يوسف الأزرق ( ت )", "جرير بن عبد الحميد ( ت )", "عبد الله بن المبارك ( خ ت س )"]);
        assert!(split_list(" B # # ").is_empty());
    }

    #[test]
    fn cleans_placeholders() {
        assert_eq!(clean(" F ".into()), "");
        assert_eq!(clean(" لم يذكرها ".into()), "");
        assert_eq!(clean(" ثقة حافظ ".into()), "ثقة حافظ");
    }
}
