type FontOptions = { subsets?: string[]; variable?: string; axes?: string[]; weight?: string[] };
const font = (_options: FontOptions) => ({ className: '', style: {}, variable: '' });
export const Inter = font;
export const Geist_Mono = font;
