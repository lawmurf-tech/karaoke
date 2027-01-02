import { expect, test } from 'vitest';
import { playable } from './playable';

const info = {
  secure_urls: ['https://sing.example.com', 'https://192.168.1.20:7843', 'https://10.0.0.2:7843'],
};
test('the same page on the host computer and over HTTPS', () => {
  expect(playable(info, { hostname: '10.0.0.2', port: '7800' }, '/stage')).toEqual({
    here: 'http://localhost:7800/stage',
    secure: 'https://10.0.0.2:7843/stage',
  });
});
test('another HTTPS address when the one in use has none', () => {
  const at = { hostname: 'karaoke.lan', port: '' };
  expect(playable(info, at, '/')).toEqual({
    here: 'http://localhost/',
    secure: 'https://sing.example.com/',
  });
  expect(playable({ secure_urls: [] }, at, '/').secure).toBeNull();
  expect(playable(null, at, '/').secure).toBeNull();
});
