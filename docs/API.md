# API

Basis: `/api`. JSON. Galat: `{"error": {"code", "message", "position?"}}` dengan kode
`bad_request`, `invalid_query`, `unauthorized`, `forbidden`, `not_found`, `conflict`,
`rate_limited`, `busy`, `timeout`, `payload_too_large`, `internal`.

**Autentikasi**: cookie `mk_session` (HttpOnly). Untuk setiap POST/PUT/DELETE oleh
pengguna login, kirim header `X-CSRF-Token` bernilai cookie `mk_csrf`.

## Publik

| Metode & path | Keterangan |
|---|---|
| `GET /healthz` | 200 bila database terjangkau |
| `GET /settings` | identitas situs, opsi login |
| `GET /home` | statistik, kategori, buku terbaru, pencarian populer, koleksi; + riwayat bila login |
| `GET /search` | pencarian (parameter di bawah) |
| `GET /search/validate?q=` | validasi & bentuk kanonik query |
| `GET /suggest?q=` | autocomplete: buku, pengarang, istilah, riwayat, populer |
| `GET /books?q&category&author&language&collection&sort&page&size` | daftar buku |
| `GET /books/{slug}` | detail buku + edisi |
| `GET /books/{slug}/editions/{edition}` | edisi + jilid |
| `GET /editions/{id}/toc` | daftar isi datar (bangun pohon dari `parent_id`) |
| `GET /editions/{id}/page?seq=` \| `?label=&volume=` | halaman; `ambiguous` bila label berulang |
| `GET /pages/{id}?q=…` | halaman + navigasi + metadata kutipan; `highlight` bila `q` diberikan |
| `GET /authors`, `/authors/{slug}`, `/categories`, `/categories/{slug}`, `/collections/{slug}` | |
| `GET /sitemap` | slug konten publik |
| `GET /files/{id}` | PDF/sampul (dengan pemeriksaan akses) |

### Parameter `/search`

`q` (wajib); `mode` = normalized\|exact\|stem\|root; `fold` = daftar `alif,ya,waw,yahamza,ta`;
`tatweel` 0/1; `clitics` 0/1; `whole` 0/1; `fuzzy` 0/1; `scope` = `body,foot,head`
(`stem`/`root` hanya mencari `body`, `head` hanya mode normalized; cakupan yang sama sekali
tidak didukung mode → 400);
`cross` 0/1; `layers` = `matn,sharh,hashiya`; `within` (boleh berulang);
filter id dipisah koma: `book, edition, volume, chapter, author, category, collection,
lang, madhhab, publisher, muhaqqiq, century, verified`; rentang: `death_min/max`,
`year_min/max`, `page_min/max`; `sort` = relevance\|title\|author\|death\|year\|position\|newest;
`order` asc/desc; `page`, `size` (≤100); `facets` 0/1.

Respons utama: `counts{segments,pages,pages_is_estimate,books,authors,occurrences_on_page}`,
`hits[]{snippet{fragments[{text,hl}]}, foot_snippet, book, authors, edition, volume, page, chapter, layer, occurrences, cross_page}`,
`facets{categories,books,authors,…}`, `did_you_mean`, `took{engine_ms,highlight_ms,enrich_ms,total_ms,cache}`.

## Akun (`/auth`)

`POST /auth/register {email,password,display_name}`, `POST /auth/login`, `POST /auth/logout`,
`GET /auth/me`, `GET /auth/google/start`, `GET /auth/google/callback`.

## Pengguna (`/me`, wajib login)

`bookmarks` (GET/POST, DELETE `/{id}`), `notes` (GET/POST, PUT/DELETE `/{id}`),
`highlights` (GET/POST `{page_id,start,end,color}` offset code point, DELETE),
`POST /me/progress {page_id}`, `GET /me/history`, `DELETE /me/history/searches`,
`saved-searches` (GET/POST/DELETE), `PUT /me/settings`,
`collections` (GET/POST, DELETE `/{id}`, POST `/{id}/books`, DELETE `/{id}/books/{book}`).

## Admin (`/admin`, sesuai izin)

| Path | Izin |
|---|---|
| `GET /admin/dashboard` | library.read_restricted |
| `GET/POST /admin/books`, `GET/PUT/DELETE /admin/books/{id}`, `POST …/cover` | edit / publish (hapus, terbit) |
| `PUT/DELETE /admin/editions/{id}`, `POST …/pdf`, `GET …/pages`, `GET …/validate`, `POST …/chapters`, `GET …/export?format=jsonl\|txt` | library.edit |
| `PUT /admin/volumes/{id}`, `PUT/DELETE /admin/chapters/{id}` | library.edit |
| `GET/PUT /admin/pages/{id}` (`expected_revision` wajib → 409 bila konflik), `GET …/revisions`, `GET …/revisions/{rev}` (diff), `POST …/revisions/{rev}/restore` | library.edit |
| `GET/POST /admin/persons`, `PUT/DELETE /admin/persons/{id}` | library.edit |
| `POST /admin/categories`, `PUT/DELETE /admin/categories/{id}` | library.edit |
| `GET/POST /admin/ref/{publishers\|tags\|collections\|languages\|madhhabs}`, `PUT/DELETE …/{id}` | library.edit |
| `GET/POST /admin/imports` (multipart `file`), `GET/PUT /admin/imports/{id}`, `POST …/commit`, `POST …/rollback` | contribute / edit / publish |
| `GET/POST /admin/users`, `PUT /admin/users/{id}`, `GET /admin/roles`, `PUT /admin/roles/{id}/permissions` | users.manage (izin peran: superadmin) |
| `GET /admin/settings`, `PUT /admin/settings/{site\|search\|registration}` | settings.manage |
| `GET /admin/analytics?days=`, `GET /admin/audit` | audit.read |
| `GET/POST /admin/jobs` (`reindex_all`, `reindex_editions`, `index_check`), `POST /admin/jobs/{id}/{pause\|resume\|cancel\|retry}`, `GET /admin/index`, `GET /admin/health` | index.manage |

Batas laju (per IP, per menit): pencarian 240, autocomplete 600, login 20 (+10 per email), registrasi 10.
