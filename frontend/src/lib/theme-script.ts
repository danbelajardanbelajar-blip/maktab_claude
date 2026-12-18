// Diterapkan sebelum render pertama agar tidak berkedip (FOUC tema). Isinya
// tetap, sehingga CSP mengizinkannya lewat hash SHA-256 (lihat src/proxy.ts).
export const themeScript = `(function(){try{var t=localStorage.getItem('mk-theme');var d=t?t==='dark':window.matchMedia('(prefers-color-scheme: dark)').matches;if(d)document.documentElement.classList.add('dark')}catch(e){}})();`;
