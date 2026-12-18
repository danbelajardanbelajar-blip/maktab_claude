"use client";

import { Loading, useApi } from "@/components/admin/shell";
import { useToast, useUser } from "@/components/providers";
import { PageTitle } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";

interface Roles {
  roles: { id: number; key: string; name: string; rank: number; permissions: string[]; users: number }[];
  permissions: { key: string; description: string }[];
}

export default function RolesAdmin() {
  const { data, error, reload } = useApi<Roles>("/admin/roles");
  const { me } = useUser();
  const toast = useToast();
  if (!data) return <Loading error={error} />;
  const editable = me?.role_key === "superadmin";
  async function toggle(roleId: number, current: string[], perm: string) {
    const next = current.includes(perm) ? current.filter((p) => p !== perm) : [...current, perm];
    try {
      await api(`/admin/roles/${roleId}/permissions`, { method: "PUT", body: next });
      void reload();
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  }
  return (
    <div className="space-y-4">
      <PageTitle title="Peran & izin" subtitle={editable ? "Centang untuk mengubah izin (hanya Super Administrator)." : "Hanya Super Administrator yang dapat mengubah izin."} />
      <div className="overflow-x-auto rounded-xl border border-border bg-surface">
        <table className="w-full text-sm">
          <thead className="bg-surface-2">
            <tr>
              <th className="px-3 py-2 text-left">Izin</th>
              {data.roles.map((r) => <th key={r.id} className="px-3 py-2 text-center">{r.name}<span className="block text-xs font-normal text-muted">{r.users} pengguna</span></th>)}
            </tr>
          </thead>
          <tbody className="divide-y divide-border">
            {data.permissions.map((p) => (
              <tr key={p.key}>
                <td className="px-3 py-2"><code className="text-xs">{p.key}</code><span className="block text-xs text-muted">{p.description}</span></td>
                {data.roles.map((r) => (
                  <td key={r.id} className="px-3 py-2 text-center">
                    <input
                      type="checkbox"
                      aria-label={`${r.name}: ${p.key}`}
                      checked={r.key === "superadmin" || r.permissions.includes(p.key)}
                      disabled={!editable || r.key === "superadmin" || r.key === "guest"}
                      onChange={() => toggle(r.id, r.permissions, p.key)}
                      className="accent-[var(--brand)]"
                    />
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p className="text-xs text-muted">Tamu = pengunjung tanpa login (hanya koleksi publik). Super Administrator selalu memiliki semua izin.</p>
    </div>
  );
}
