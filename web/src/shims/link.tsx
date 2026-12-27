import { forwardRef, type AnchorHTMLAttributes } from 'react';
import { Link as RouterLink, type To } from 'react-router';
type Href = string | { pathname?: string; query?: Record<string, string | number | string[] | undefined>; hash?: string };
export function hrefTo(href: Href): To {
  if (typeof href === 'string') return href;
  const query = new URLSearchParams();
  for (const [k,v] of Object.entries(href.query ?? {})) if (v !== undefined) for (const x of Array.isArray(v) ? v : [v]) query.append(k,String(x));
  return {pathname:href.pathname,search:query.size ? `?${query}` : '',hash:href.hash};
}
type Props = Omit<AnchorHTMLAttributes<HTMLAnchorElement>, 'href'> & {href: Href; prefetch?: boolean | null; replace?: boolean; scroll?: boolean};
export default forwardRef<HTMLAnchorElement, Props>(function Link({href,prefetch: _prefetch,replace,scroll=true,onClick,...props},ref) {
 return <RouterLink {...props} ref={ref} to={hrefTo(href)} replace={replace} preventScrollReset={!scroll} onClick={onClick} />;
});
