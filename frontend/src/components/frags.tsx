import { displayText } from "@/lib/search-url";
import type { Fragment, Snippet } from "@/lib/types";

/** Render fragmen teks asli dengan highlight. Teks dirender sebagai teks
 *  biasa (React meng-escape semua karakter) — tidak ada HTML dari data. */
export function Frags({ fragments }: { fragments: Fragment[] }) {
  return (
    <>
      {fragments.map((f, i) =>
        f.hl ? (
          <mark key={i} className="hl">
            {displayText(f.text)}
          </mark>
        ) : (
          <span key={i}>{displayText(f.text)}</span>
        ),
      )}
    </>
  );
}

export function SnippetView({ snippet }: { snippet: Snippet }) {
  return (
    <>
      {snippet.truncated_start ? <span className="text-subtle">… </span> : null}
      <Frags fragments={snippet.fragments} />
      {snippet.truncated_end ? <span className="text-subtle"> …</span> : null}
    </>
  );
}

export function snippetText(s: Snippet | null): string {
  return s ? s.fragments.map((f) => f.text).join("") : "";
}
