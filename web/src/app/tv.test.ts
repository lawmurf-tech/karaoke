import { afterEach, expect, test, vi } from 'vitest';
import { canPresent, castError, tv } from './tv.svelte';

const err = (name: string) => Object.assign(new Error(name), { name });
afterEach(() => {
  tv.stop();
  vi.unstubAllGlobals();
});
class Link extends EventTarget {
  state = 'connecting';
  terminate = vi.fn();
}
const browser = (start: () => Promise<unknown>) => {
  const urls: string[][] = [];
  vi.stubGlobal('location', { href: 'http://localhost:7800/songs?q=x' });
  vi.stubGlobal(
    'PresentationRequest',
    class {
      constructor(u: string[]) {
        urls.push(u);
      }
      start = start;
    },
  );
  return urls;
};

test('only the host computer itself can send the stage to a TV', () => {
  expect(canPresent({ hostname: 'localhost' }, true)).toBe(true);
  expect(canPresent({ hostname: '192.168.1.20' }, true)).toBe(false);
  expect(canPresent({ hostname: 'localhost' }, false)).toBe(false);
});
test('closing the picker is not an error', () => {
  expect(castError(err('NotAllowedError'))).toBeNull();
  expect(castError(err('AbortError'))).toBeNull();
  expect(castError(err('NotFoundError'))).toBe('none');
  expect(castError(err('OperationError'))).toBe('failed');
});
test('opens the stage on the TV until the TV ends it', async () => {
  const link = new Link(),
    urls = browser(async () => link);
  expect(await tv.start()).toBe(true);
  expect(urls).toEqual([['http://localhost:7800/stage']]);
  expect(tv.on).toBe(true);
  link.dispatchEvent(new Event('terminate'));
  expect(tv.on).toBe(false);
});
test('stopping ends the connection, and a failed start can be tried again', async () => {
  browser(() => Promise.reject(err('NotAllowedError')));
  expect(await tv.start()).toBe(false);
  expect(tv.busy).toBe(false);
  const link = new Link();
  browser(async () => link);
  await tv.start();
  tv.stop();
  expect(link.terminate).toHaveBeenCalledOnce();
  expect(tv.on).toBe(false);
});
