import { ApiFail, type SearchHit } from '@/lib/api';
import { t } from '@/lib/i18n';
import { platformOf } from './parse';

/** A Spotify link, which the server answers with a video from YouTube. */
export const isSpotify = (url: string | undefined) => !!url && platformOf(url) === 'spotify';
/** The names stated by Spotify, sent along with an import. They are better than the video's title. */
export const named = (h: SearchHit): { title?: string; artist?: string } =>
  h.matched ? { title: h.matched.title, artist: h.matched.artist } : {};
/** The same song with another of its videos. The choices stay the same, the chosen one is first. */
export function swap(h: SearchHit, url: string): SearchHit {
  const m = h.matched,
    to = m?.others.find((o) => o.url === url);
  if (!m || !to) return h;
  const old = { ...h, matched: null };
  return {
    ...to,
    matched: { ...m, uncertain: false, others: m.others.map((o) => (o === to ? old : o)) },
  };
}
/** Every video of the song, the best one first. */
export const versions = (h: SearchHit): SearchHit[] => [
  h,
  ...(h.matched?.others ?? []).map((o) => swap(h, o.url)),
];
/** What went wrong with a Spotify link; null when the usual description fits. */
export function spotifyWhy(url: string, e: unknown): string | null {
  if (!isSpotify(url) || !(e instanceof ApiFail)) return null;
  switch (e.code) {
    case 'unsupported_format':
    case 'invalid_input':
      return t('import.spotify.single');
    case 'not_found':
      return t('import.spotify.missing');
    case 'source_unavailable':
      return t('import.spotify.unreadable');
    default:
      return null;
  }
}
