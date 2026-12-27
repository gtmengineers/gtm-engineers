// Supabase settings. Sign-in switches on with the project's URL and anon key set; without them (local development and
// tests only) everyone is one local owner.

export function supabaseEnv(): { url: string; anon: string } | null {
  const url = import.meta.env.VITE_SUPABASE_URL, anon = import.meta.env.VITE_SUPABASE_ANON_KEY;
  return url && anon ? { url, anon } : null;
}

/** Real sign-in is on: a Supabase project is configured. */
export const authOn = () => !!supabaseEnv();
