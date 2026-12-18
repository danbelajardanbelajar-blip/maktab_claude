"use client";

import { useState, type Dispatch, type SetStateAction } from "react";

/**
 * State lokal yang diinisialisasi dari sebuah nilai dan **direset** setiap kali
 * nilai itu berubah (mis. formulir yang diisi dari data API, atau teks kotak
 * pencarian yang mengikuti URL). Memakai pola resmi React "menyesuaikan state
 * saat prop berubah" (setState selama render, bukan di useEffect), sehingga tidak
 * ada render berantai.
 * https://react.dev/learn/you-might-not-need-an-effect#adjusting-some-state-when-a-prop-changes
 */
export function useResetOnChange<D, S>(dep: D, init: (dep: D) => S): [S, Dispatch<SetStateAction<S>>] {
  const [state, setState] = useState<S>(() => init(dep));
  const [prev, setPrev] = useState<D>(dep);
  if (!Object.is(prev, dep)) {
    setPrev(dep);
    setState(init(dep));
  }
  return [state, setState];
}
