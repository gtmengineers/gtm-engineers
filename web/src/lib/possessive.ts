/** "Acme" → "Acme's", "GTM Engineers" → "GTM Engineers'" (a name ending in s takes only the apostrophe). */
export const their = (name: string) => (/s$/i.test(name.trim()) ? `${name}'` : `${name}'s`);
