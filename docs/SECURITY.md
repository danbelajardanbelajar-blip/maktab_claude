# Keamanan

| Kontrol | Implementasi |
|---|---|
| Hash kata sandi | Argon2id (crate `argon2` 0.6, parameter bawaan), verifikasi waktu-konstan; login memakai hash tiruan untuk menyamakan waktu respons pengguna tidak dikenal |
| Sesi | Token acak 256-bit di cookie `HttpOnly; SameSite=Lax; Secure` (produksi); DB hanya menyimpan SHA-256; kedaluwarsa 30 hari; pembersihan berkala; sesi dihapus saat akun dinonaktifkan |
| CSRF | Token per sesi (cookie `mk_csrf` + header `X-CSRF-Token`, dibandingkan waktu-konstan) wajib untuk semua mutasi oleh pengguna login; diuji (403 tanpa/salah token) |
| OAuth Google | Authorization code + `state` + PKCE (S256), email harus terverifikasi. *Belum diuji end-to-end (butuh kredensial Google).* |
| RBAC | Peran Tamu…Super Administrator, izin granular (`role_permissions`); pemeriksaan di setiap handler; admin tidak dapat mengelola peringkat setara/lebih tinggi; hanya superadmin mengubah izin |
| Akses konten | Tingkat akses per buku/status diterapkan di SQL **dan** sebagai filter wajib indeks pada pencarian, autocomplete, faset, cuplikan, jumlah hasil; kunci cache menyertakan cakupan akses |
| SQL injection | Semua query terparameter (SQLx `bind`); identifier SQLite import divalidasi `[A-Za-z0-9_]` |
| XSS | React meng-escape seluruh teks; highlight dikirim sebagai fragmen teks (bukan HTML); HTML import diubah menjadi teks, tidak pernah dirender; JSON-LD di-escape `<` |
| Header | CSP (`default-src 'self'`, `object-src 'none'`, `frame-ancestors 'self'`), `X-Content-Type-Options`, `Referrer-Policy`, `X-Frame-Options`, `Permissions-Policy`, HSTS (Caddy) |
| Batas | Body request (`MAX_UPLOAD_MB`, Caddy `request_body`), timeout request, kompleksitas query (512 karakter, 32 kata, kedalaman 8, NEAR ≤ 20, wildcard minimal), offset pagination ≤ 1.000, semaphore pencarian |
| Rate limit | Per IP/menit: pencarian 240, autocomplete 600, login 20 (+10 per email), registrasi 10 (in-process; multi-instance → pindah ke Valkey/proxy) |
| Unggahan | Deteksi magic bytes; sampul hanya PNG/JPEG/WebP; nama disk = SHA-256 (tanpa path traversal); ZIP dibatasi entri/ukuran (zip bomb); XML tanpa DOCTYPE/ENTITY (XXE); tidak ada eksekusi kode |
| Berkas | `/api/files/{id}` memeriksa akses edisi; berkas import hanya untuk editor |
| Rahasia | Tidak ada kredensial di source; `.env.example` tanpa nilai asli; `.env*` diabaikan git |
| Jaringan | Hanya Caddy terekspos; PostgreSQL/backend/frontend internal; Uptime Kuma hanya `127.0.0.1` |
| Audit | Perubahan teks, metadata, pengguna, peran, pengaturan, import/rollback, ekspor, pekerjaan → `audit_logs` |

## Catatan & keterbatasan

- CSP memakai `'unsafe-inline'` untuk skrip (skrip tema awal & runtime Next tanpa nonce).
  Peningkatan: CSP berbasis nonce via `proxy.ts` (membuat semua halaman dinamis).
- Passkey/WebAuthn belum diimplementasikan (roadmap).
- Pemindaian dependensi: jalankan `cargo audit` (pasang `cargo install cargo-audit`) dan
  `npm audit` di CI; belum dijalankan dalam sesi pengembangan ini.
- `RATE_LIMIT_ENABLED=false` hanya untuk benchmark lokal.
