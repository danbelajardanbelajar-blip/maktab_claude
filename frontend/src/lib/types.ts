export interface Fragment {
  text: string;
  hl?: boolean;
}

export interface Snippet {
  fragments: Fragment[];
  truncated_start: boolean;
  truncated_end: boolean;
}

export interface AuthorRef {
  id: number;
  slug: string;
  name: string;
  death_h?: number | null;
  full_name?: string | null;
}

export interface SearchHit {
  seg_id: number;
  page_id: number;
  score: number;
  layer: "body" | "matn" | "sharh" | "hashiya";
  occurrences: number;
  cross_page: boolean;
  snippet: Snippet | null;
  foot_snippet: Snippet | null;
  book: { id: number; slug: string; title: string; status: string; access_level: number };
  authors: AuthorRef[];
  edition: { id: number; slug: string; label: string; year_ce: number | null; year_h: number | null; publisher: string | null };
  volume: { number: number; label: string | null };
  page: { seq: number; label: string | null; printed_no: number | null };
  chapter: string | null;
}

export interface FacetItem {
  id: number;
  label: string;
  count: number;
}

export interface SearchResponse {
  query: { q: string; canonical: string; within: string[]; options: Record<string, unknown>; sort: string; order: string };
  counts: {
    segments: number;
    pages: number | null;
    pages_is_estimate: boolean | null;
    books: number | null;
    authors: number | null;
    occurrences_on_page: number;
  };
  page: number;
  size: number;
  max_page: number;
  hits: SearchHit[];
  facets: Record<string, FacetItem[]> | null;
  did_you_mean: { query: string; changes: [string, string][] } | null;
  /** Kitab yang judulnya cocok dengan query (koleksi Syamilah, halaman 1). */
  title_matches?: { id: number; slug: string; title: string; author: string | null; pages: number | null }[];
  fuzzy: boolean;
  index_docs: number;
  took: { engine_ms: number; highlight_ms: number; enrich_ms: number; total_ms: number; cache: boolean };
}

export interface BookCard {
  id: number;
  slug: string;
  title: string;
  short_title: string | null;
  authors: AuthorRef[] | null;
  language: string | null;
  page_count: number | null;
  volume_count: number | null;
  status: string;
  verification: string;
  created_at: string;
}

export interface PageData {
  id: number;
  seq: number;
  printed_no: number | null;
  label: string | null;
  pdf_page: number | null;
  kind: string;
  text: string;
  revision: number;
  updated_at: string;
  footnotes: { ord: number; marker: string | null; text: string }[];
  layers: { layer: "matn" | "sharh" | "hashiya"; text: string }[];
  volume: { id: number; number: number; label: string | null; pdf_file_id: number | null };
  chapter: { id: number; title: string } | null;
  breadcrumb: { id: number; title: string }[];
  nav: { prev: number | null; next: number | null; total: number; first_seq?: number | null; last_seq?: number | null };
  book: { id: number; slug: string; title: string; direction: string | null; language_code: string | null };
  edition: {
    id: number;
    slug: string;
    label: string;
    publisher: string | null;
    year_ce: number | null;
    year_h: number | null;
    place: string | null;
    printing: string | null;
    pdf_file_id: number | null;
    verification: string;
  };
  authors: AuthorRef[];
  contributors: { role: string; name: string }[];
  highlight: { fragments: Fragment[]; count: number; footnotes: Fragment[][]; footnote_count: number } | null;
  /** Halaman terkait matan ↔ syarah (koleksi Syamilah). */
  related?: { relation: "sharh" | "matn"; book: { id: number; slug: string; title: string }; page_id: number; seq: number; volume: number; label: string }[];
  user: {
    bookmark_id: number | null;
    highlights: { id: number; quote: string; start: number; end: number; color: string }[];
    notes: { id: number; quote: string | null; body: string; updated_at: string }[];
  } | null;
  ambiguous?: number[];
}

export interface TocItem {
  id: number;
  parent_id: number | null;
  title: string;
  level: number;
  ord: number;
  page_id: number | null;
  seq: number | null;
  label: string | null;
  volume: number | null;
}

export interface Me {
  id: number;
  email: string;
  display_name: string;
  role_key: string;
  role_name: string;
  role_rank: number;
  permissions: string[];
}

export function can(me: Me | null | undefined, perm: string): boolean {
  if (!me) return false;
  return me.role_key === "superadmin" || me.permissions.includes(perm);
}
