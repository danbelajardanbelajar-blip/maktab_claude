-- Koleksi pribadi dapat memuat kitab dari sumber eksternal (SHAMELA_DB).
--   source = 0 : books.id PostgreSQL
--   source = 1 : bkid kitab Syamilah
ALTER TABLE collection_books ADD COLUMN source SMALLINT NOT NULL DEFAULT 0;
ALTER TABLE collection_books DROP CONSTRAINT IF EXISTS collection_books_book_id_fkey;
ALTER TABLE collection_books DROP CONSTRAINT IF EXISTS collection_books_pkey;
ALTER TABLE collection_books ADD PRIMARY KEY (collection_id, source, book_id);

-- Pengganti ON DELETE CASCADE untuk buku PostgreSQL.
CREATE OR REPLACE FUNCTION collection_books_book_cleanup() RETURNS trigger AS $$
BEGIN
    DELETE FROM collection_books WHERE source = 0 AND book_id = OLD.id;
    RETURN OLD;
END $$ LANGUAGE plpgsql;

CREATE TRIGGER books_collection_cleanup AFTER DELETE ON books
    FOR EACH ROW EXECUTE FUNCTION collection_books_book_cleanup();
