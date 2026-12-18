"use client";

import { api } from "./api";

// Konversi antara JSON WebAuthn dari server (base64url) dan objek biner
// yang dibutuhkan API browser `navigator.credentials`.

function b64urlToBuf(s: string): ArrayBuffer {
  const pad = "=".repeat((4 - (s.length % 4)) % 4);
  const bin = atob((s + pad).replace(/-/g, "+").replace(/_/g, "/"));
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out.buffer;
}

function bufToB64url(b: ArrayBuffer | null | undefined): string | null {
  if (!b) return null;
  const bytes = new Uint8Array(b);
  let s = "";
  for (const x of bytes) s += String.fromCharCode(x);
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

type Json = Record<string, unknown>;
type CredDesc = { id: string; type: "public-key"; transports?: AuthenticatorTransport[] };

export function passkeysSupported(): boolean {
  return typeof window !== "undefined" && "PublicKeyCredential" in window && !!navigator.credentials;
}

/** Daftarkan passkey baru untuk akun yang sedang login. */
export async function registerPasskey(name: string): Promise<void> {
  const { ticket, options } = await api<{ ticket: string; options: { publicKey: Json } }>("/me/passkeys/register/start", { method: "POST", body: {} });
  const pk = options.publicKey as Json & { challenge: string; user: Json & { id: string }; excludeCredentials?: CredDesc[]; authenticatorSelection?: Json };
  const publicKey = {
    ...pk,
    challenge: b64urlToBuf(pk.challenge),
    user: { ...pk.user, id: b64urlToBuf(pk.user.id) },
    excludeCredentials: (pk.excludeCredentials ?? []).map((c) => ({ ...c, id: b64urlToBuf(c.id) })),
    // Kredensial harus tersimpan di authenticator (discoverable) agar login tanpa email bisa.
    authenticatorSelection: { ...(pk.authenticatorSelection ?? {}), residentKey: "required", requireResidentKey: true, userVerification: "required" },
  } as unknown as PublicKeyCredentialCreationOptions;
  const cred = (await navigator.credentials.create({ publicKey })) as PublicKeyCredential | null;
  if (!cred) throw new Error("Pendaftaran passkey dibatalkan");
  const r = cred.response as AuthenticatorAttestationResponse;
  const credential = {
    id: cred.id,
    rawId: bufToB64url(cred.rawId),
    type: cred.type,
    response: {
      attestationObject: bufToB64url(r.attestationObject),
      clientDataJSON: bufToB64url(r.clientDataJSON),
      transports: typeof r.getTransports === "function" ? r.getTransports() : undefined,
    },
    extensions: cred.getClientExtensionResults?.() ?? {},
  };
  await api("/me/passkeys/register/finish", { method: "POST", body: { ticket, name, credential } });
}

/** Login dengan passkey (authenticator memilih akun). */
export async function loginWithPasskey(): Promise<void> {
  const { ticket, options } = await api<{ ticket: string; options: { publicKey: Json } }>("/auth/passkey/login/start", { method: "POST", body: {} });
  const pk = options.publicKey as Json & { challenge: string; allowCredentials?: CredDesc[] };
  const publicKey = {
    ...pk,
    challenge: b64urlToBuf(pk.challenge),
    allowCredentials: (pk.allowCredentials ?? []).map((c) => ({ ...c, id: b64urlToBuf(c.id) })),
  } as unknown as PublicKeyCredentialRequestOptions;
  const cred = (await navigator.credentials.get({ publicKey })) as PublicKeyCredential | null;
  if (!cred) throw new Error("Login passkey dibatalkan");
  const r = cred.response as AuthenticatorAssertionResponse;
  const credential = {
    id: cred.id,
    rawId: bufToB64url(cred.rawId),
    type: cred.type,
    response: {
      authenticatorData: bufToB64url(r.authenticatorData),
      clientDataJSON: bufToB64url(r.clientDataJSON),
      signature: bufToB64url(r.signature),
      userHandle: bufToB64url(r.userHandle),
    },
    extensions: cred.getClientExtensionResults?.() ?? {},
  };
  await api("/auth/passkey/login/finish", { method: "POST", body: { ticket, credential } });
}
