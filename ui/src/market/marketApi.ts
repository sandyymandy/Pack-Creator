import { inApp } from '../api';

/** The pack's marketplace page, as the window keeps it (`marketplace.rs`). */
export interface Need { id: string; version: string }

export interface Page {
  id: string;
  version: string;
  name: string;
  author: string;
  summary: string;
  description: string;
  changes: string;
  /** The versions of Pleasure Horizons it works with, such as `>=1.0.0 <2.0.0`. Empty for any. */
  ph: string;
  tags: string[];
  credits: string[];
  dependencies: Need[];
}

export interface Picture { name: string; width: number | null; height: number | null; size: number }
export interface Problem { field: string; message: string; error: boolean }
export interface PackError { file: string; line: number; message: string }
export interface Exported { path: string; size: number; files: number; contents: string }

export interface MarketView {
  page: Page;
  pictures: { thumbnail: Picture | null; gallery: Picture[] };
  contents: Record<string, number>;
  contents_text: string;
  problems: Problem[];
  file_name: string;
  export_dir: string;
  exported_before: number | null;
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!inApp) throw new Error('The marketplace page needs the Pack Creator window.');

  const { invoke } = await import('@tauri-apps/api/core');

  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw new Error(typeof error === 'string' ? error : (error as Error).message ?? String(error));
  }
}

export const market = {
  page: () => call<MarketView>('market_page'),
  save: (page: Page) => call<MarketView>('market_save', { page }),
  picture: (name: string) => call<string>('market_picture', { name }),
  putFile: (slot: string, path: string) => call<MarketView>('market_put_picture', { slot, path, data: null }),
  putData: (slot: string, data: string) => call<MarketView>('market_put_picture', { slot, path: null, data }),
  remove: (name: string) => call<MarketView>('market_remove_picture', { name }),
  order: (order: string[]) => call<MarketView>('market_order_pictures', { order }),
  packErrors: () => call<PackError[]>('market_pack_errors'),
  export: () => call<Exported>('market_export'),
  showExport: (path: string) => call<void>('market_show_export', { path })
};

/** The kinds of thing a pack can hold, in the game's order: its name in `contents`, its title, and the words for one and many. */
export const KINDS: [string, string, string, string][] = [
  ['girls', 'Girls', 'girl', 'girls'],
  ['parts', 'Parts', 'part', 'parts'],
  ['clothing', 'Clothing', 'outfit piece', 'outfit pieces'],
  ['scenes', 'Scenes', 'scene', 'scenes'],
  ['skins', 'Skins', 'skin', 'skins'],
  ['other', 'Other', 'other', 'other']
];

export function countWords(key: string, n: number): string {
  const kind = KINDS.find(k => k[0] === key);

  return kind ? `${n} ${n === 1 ? kind[2] : kind[3]}` : `${n} ${key}`;
}

/** The "from" and "before" of a range such as `>=1.0.0 <2.0.0`, or null when it is written some other way. */
export function splitRange(range: string): { from: string; before: string } | null {
  const text = range.trim();

  if (!text) return { from: '', before: '' };

  const match = /^(?:>=(\S+))?\s*(?:<(\S+))?$/.exec(text);

  return match && (match[1] || match[2]) ? { from: match[1] ?? '', before: match[2] ?? '' } : null;
}

export function joinRange(from: string, before: string): string {
  return [from.trim() && '>=' + from.trim(), before.trim() && '<' + before.trim()].filter(Boolean).join(' ');
}

/** A range in words, the way the game says it: "0.9.0 or later, before 2.0.0". */
export function rangeWords(range: string): string {
  const parts = splitRange(range);

  if (!parts) return range;
  if (!parts.from && !parts.before) return 'any version';
  if (!parts.before) return `${parts.from} or later`;
  if (!parts.from) return `before ${parts.before}`;
  return `${parts.from} or later, before ${parts.before}`;
}

export function sizeWords(bytes: number): string {
  return bytes < 100 * 1024 ? `${Math.max(1, Math.round(bytes / 1024))} KB` : `${(bytes / 1048576).toFixed(1)} MB`;
}

/** "today", "yesterday", or the date. */
export function whenWords(seconds: number): string {
  const then = new Date(seconds * 1000);
  const days = Math.floor((new Date().setHours(0, 0, 0, 0) - new Date(then).setHours(0, 0, 0, 0)) / 86400000);

  if (days <= 0) return 'today';
  if (days === 1) return 'yesterday';
  return then.toLocaleDateString();
}

/** Makes a picture fit: at most `max` a side, and for the thumbnail cut to a square from its middle. Returns a PNG data URL. */
export async function fitPicture(src: string, max: number, square: boolean): Promise<string> {
  const image = new Image();

  image.src = src;
  await image.decode();

  let sx = 0, sy = 0, sw = image.naturalWidth, sh = image.naturalHeight;

  if (square) {
    const side = Math.min(sw, sh);

    sx = Math.floor((sw - side) / 2);
    sy = Math.floor((sh - side) / 2);
    sw = sh = side;
  }

  const scale = Math.min(1, max / Math.max(sw, sh));
  const canvas = document.createElement('canvas');

  canvas.width = Math.round(sw * scale);
  canvas.height = Math.round(sh * scale);

  const context = canvas.getContext('2d')!;

  context.imageSmoothingQuality = 'high';
  context.drawImage(image, sx, sy, sw, sh, 0, 0, canvas.width, canvas.height);
  return canvas.toDataURL('image/png');
}
