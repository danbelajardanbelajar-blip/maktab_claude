//! Pemrosesan teks untuk MAKTAB.
//!
//! Crate ini **tidak pernah** mengubah teks sumber. Semua fungsi menerima teks
//! asli dan menghasilkan representasi turunan (token ternormalisasi) yang
//! selalu membawa offset byte ke teks asli, sehingga highlight dan kutipan
//! dapat selalu ditampilkan dari teks asli.

pub mod arabic;
pub mod normalize;
pub mod offsets;
pub mod root;
pub mod stem;
pub mod tokenize;

pub use normalize::{NormalizeOptions, normalize_token};
pub use tokenize::{RawToken, tokenize};
