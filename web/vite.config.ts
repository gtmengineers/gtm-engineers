import { defineConfig, type Plugin } from 'vite';
import react from '@vitejs/plugin-react';
import postcss from 'postcss';
import { readFileSync } from 'node:fs';
// The new look's own PostCSS settings (Tailwind + agent scoping), as in the Next app: they run on its style file only.
import agentPostcss from './src/components/agent-ui/styles/postcss.config.mjs';
const local = (file: string) => new URL(file, import.meta.url).pathname;
// Built into the screens, as the desktop build of the Next app did (scripts/desktop-stage.sh): live mode (no demo data)
// and the data contracts served by the server (data-live.txt, a copy of the app's deploy/data-live.txt).
const BUILD_ENV = {
  NEXT_PUBLIC_APP_MODE: process.env.NEXT_PUBLIC_APP_MODE ?? 'live',
  // One id per comma or line, as check:live-ids reads it (and Delete chat; to the demo: "demo: no action handler").
  NEXT_PUBLIC_DATA_LIVE: process.env.NEXT_PUBLIC_DATA_LIVE ?? readFileSync(local('./data-live.txt'), 'utf8').split(/[\n,]/).map((x) => x.replace(/#.*/, '').trim()).filter(Boolean).join(','),
};
const AGENT_CSS = local('./src/components/agent-ui/styles/agent.css');
function agentStyles(): Plugin {
  return {
    name: 'agent-styles',
    enforce: 'pre',
    async transform(code, id) {
      if (id.split('?')[0] !== AGENT_CSS) return null;
      const plugins = agentPostcss.plugins.map((p: unknown) => (Array.isArray(p) ? null : p)).filter(Boolean);
      const tailwind = (await import('@tailwindcss/postcss')).default;
      const out = await postcss([tailwind({}), ...plugins]).process(code, { from: id });
      for (const m of out.messages) if (m.type === 'dependency') this.addWatchFile(m.file);
      return { code: out.css, map: null };
    },
  };
}
export default defineConfig({define:Object.fromEntries(Object.entries(BUILD_ENV).map(([k,v])=>[`process.env.${k}`,JSON.stringify(v)])),plugins:[agentStyles(),react()],resolve:{alias:{'next/link':local('./src/shims/link.tsx'),'next/navigation':local('./src/shims/navigation.tsx'),'next/font/google':local('./src/shims/font.ts'),'next/dynamic':local('./src/shims/dynamic.tsx'),'@':local('./src')}},build:{chunkSizeWarningLimit:1500,rollupOptions:{output:{manualChunks:(id:string)=>(id.includes('/src/lib/store') ? 'store' : id.includes('/src/components/outbound-table/') ? 'outbound-table' : undefined)}}}});
