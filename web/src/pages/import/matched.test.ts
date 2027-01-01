import { afterEach, expect, test, vi } from 'vitest';
import { api, ApiFail, type ErrorCode, type SearchHit } from '@/lib/api';
import { t } from '@/lib/i18n';
import { named, spotifyWhy, swap, versions } from './matched';
import { listKind, platformOf, urls } from './parse';
import { imports as im } from './store.svelte';

const LINK = 'https://open.spotify.com/track/3AJwUDP919kvQ9QcozQPxg';
const video = (n: string, o: object = {}): SearchHit => ({
  platform: 'youtube',
  external_id: n,
  url: `https://www.youtube.com/watch?v=${n}`,
  title: `Video ${n}`,
  uploader: 'u',
  duration_ms: 1000,
  ...o,
});
const song = (): SearchHit =>
  video('a', {
    song_id: 'A',
    matched: {
      title: 'Song',
      artist: 'Band',
      duration_ms: 1000,
      uncertain: true,
      others: [video('b', { duration_ms: 2000 }), video('c')],
    },
  });
const fail = (code: ErrorCode) => new ApiFail({ code, message: '', retryable: false }, 400);
const job = () => ({ id: 'j', state: 'queued', stages: [], created_at: 0 }) as never;
afterEach(() => {
  vi.restoreAllMocks();
  im.drafts = [];
});

test('recognises Spotify links', () => {
  expect(platformOf(LINK)).toBe('spotify');
  expect(platformOf('https://open.spotify.com.evil.test/track/x')).toBe('other');
  expect(urls(LINK.replace('https://', ''))).toEqual([LINK]);
});

test('tells Spotify songs from lists', () => {
  const kind = (path: string) =>
    listKind(`https://open.spotify.com/${path}/3AJwUDP919kvQ9QcozQPxg`);
  for (const p of ['album', 'playlist', 'intl-de/album', 'user/someone/playlist'])
    expect(kind(p), p).toBe('list');
  for (const p of ['track', 'intl-de/track', 'artist', 'episode']) expect(kind(p), p).toBeNull();
});

test('another video keeps the names and the number of choices', () => {
  const s = swap(song(), video('b').url);
  expect(s).toMatchObject({ external_id: 'b', duration_ms: 2000 });
  // The mark for being in the library belongs to the video.
  expect(s.song_id).toBeUndefined();
  expect(s.matched).toMatchObject({ title: 'Song', artist: 'Band', uncertain: false });
  expect(s.matched!.others.map((o) => o.external_id)).toEqual(['a', 'c']);
  expect(swap(s, song().url)).toMatchObject({ external_id: 'a', song_id: 'A' });
  expect(swap(song(), 'https://unknown')).toEqual(song());
  expect(versions(song()).map((h) => h.external_id)).toEqual(['a', 'b', 'c']);
  expect(versions(song()).every((h) => named(h).title === 'Song')).toBe(true);
  expect(named(video('a'))).toEqual({});
  expect(versions(video('a'))).toHaveLength(1);
});

test('explains what is wrong with a Spotify link', () => {
  expect(spotifyWhy(LINK, fail('unsupported_format'))).toBe(t('import.spotify.single'));
  expect(spotifyWhy(LINK, fail('not_found'))).toBe(t('import.spotify.missing'));
  expect(spotifyWhy(LINK, fail('source_unavailable'))).toBe(t('import.spotify.unreadable'));
  expect(spotifyWhy(LINK, fail('offline'))).toBeNull();
  expect(spotifyWhy('https://youtu.be/x', fail('not_found'))).toBeNull();
});

test('a prepared song is imported from YouTube under the name from Spotify', async () => {
  vi.spyOn(api, 'resolveLinks').mockResolvedValue([song()]);
  const sent = vi.spyOn(api, 'importSong').mockImplementation(async () => job());
  im.addUrls([LINK]);
  expect(im.drafts[0]).toMatchObject({ error: null, blocked: false });
  await vi.waitFor(() => expect(im.drafts[0].match).toBeTruthy());
  im.change(im.drafts[0], video('c').url);
  expect(im.drafts[0].song_id).toBeFalsy();
  await im.start(im.drafts[0]);
  expect(sent.mock.calls[0][0]).toMatchObject({
    source: { type: 'url', url: video('c').url },
    title: 'Song',
    artist: 'Band',
  });
});

test('a title typed by the user wins', async () => {
  vi.spyOn(api, 'resolveLinks').mockResolvedValue([song()]);
  const sent = vi.spyOn(api, 'importSong').mockImplementation(async () => job());
  im.addUrls([LINK]);
  im.drafts[0].title = 'Mine';
  await vi.waitFor(() => expect(im.drafts[0].match).toBeTruthy());
  await im.start(im.drafts[0]);
  expect(sent.mock.calls[0][0]).toMatchObject({ title: 'Mine', artist: 'Band' });
});

test('a Spotify address is never sent as an import', async () => {
  const ask = vi.spyOn(api, 'resolveLinks').mockResolvedValue([]);
  const sent = vi.spyOn(api, 'importSong').mockImplementation(async () => job());
  im.addUrls([LINK]);
  await vi.waitFor(() => expect(im.drafts[0].error).toBe(t('import.spotify.none')));
  ask.mockRejectedValue(fail('source_unavailable'));
  expect(await im.start(im.drafts[0])).toBe(false);
  expect(im.drafts[0].error).toBe(t('import.spotify.unreadable'));
  expect(sent).not.toHaveBeenCalled();
});

test('requests and lists use the names from Spotify', async () => {
  const one = vi.spyOn(api, 'importSong').mockImplementation(async () => job());
  await im.playOnce(song());
  expect(one.mock.calls[0][0]).toMatchObject({ title: 'Song', artist: 'Band' });
  const many = vi.spyOn(api, 'importBatch').mockImplementation(async (l) => l.map(job));
  const h = { ...song(), song_id: null };
  im.batch = { urls: [], phase: 'ready', error: null, hits: [h, video('z')], missing: 0 };
  im.picked = new Set([h.url, video('z').url]);
  await im.startBatch();
  expect(many.mock.calls[0][0][0]).toMatchObject({ title: 'Song', artist: 'Band' });
  expect(many.mock.calls[0][0][1].title).toBeUndefined();
});

test('the song page lists every video of the song', async () => {
  vi.spyOn(api, 'resolveLinks').mockResolvedValue([song()]);
  await im.link(LINK, LINK);
  expect(im.hits.map((h) => h.external_id)).toEqual(['a', 'b', 'c']);
  vi.spyOn(api, 'resolveLinks').mockRejectedValue(fail('not_found'));
  await im.link(LINK, LINK);
  expect(im.linkWhy).toBe(t('import.spotify.missing'));
});

/** A lookup that answers when told to. */
function slow() {
  let answer = (_: SearchHit[]) => {};
  vi.spyOn(api, 'resolveLinks').mockReturnValue(new Promise((r) => (answer = r)));
  return (...h: SearchHit[]) => answer(h);
}
test('importing waits for the video that is still being looked up', async () => {
  const answer = slow(),
    sent = vi.spyOn(api, 'importSong').mockImplementation(async () => job());
  im.addUrls([LINK]);
  const both = Promise.all([im.start(im.drafts[0]), im.start(im.drafts[0])]);
  answer({ ...song(), song_id: null });
  expect(await both).toEqual([true, false]);
  expect(sent).toHaveBeenCalledTimes(1);
  expect(sent.mock.calls[0][0]).toMatchObject({ source: { url: video('a').url } });
});

test('a song that was removed or is in the library is not imported', async () => {
  const sent = vi.spyOn(api, 'importSong').mockImplementation(async () => job());
  let answer = slow();
  im.addUrls([LINK]);
  let going = im.start(im.drafts[0]);
  im.drop(im.drafts[0].key);
  answer({ ...song(), song_id: null });
  expect(await going).toBe(false);
  answer = slow();
  im.addUrls([LINK]);
  going = im.start(im.drafts[0]);
  answer(song());
  expect(await going).toBe(false);
  expect(im.drafts[0]).toMatchObject({ busy: false, song_id: 'A' });
  expect(sent).not.toHaveBeenCalled();
});

test('a result prepared for importing is named as on Spotify', () => {
  expect(im.fromHit(song())).toMatchObject({ title: 'Song', artist: 'Band' });
});
