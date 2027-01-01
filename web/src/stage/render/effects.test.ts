import { expect, test } from 'vitest';
import { headlight, lively, shine, sparks } from './effects';
import { BACKDROPS, isScene, pulse, sceneWidth, SCENES } from './scenes';

// Two words with a breath of two seconds between them.
const cells = [
  { a: 1000, b: 2000, x0: 0, x1: 100 },
  { a: 4000, b: 5000, x0: 100, x1: 200 },
];

test('sparks fly only while words are sung, and the same ones after a pause', () => {
  expect(sparks(cells, 900, 50)).toEqual([]);
  const now = sparks(cells, 1500, 50);
  expect(now.length).toBeGreaterThan(5);
  expect(sparks(cells, 1500, 50)).toEqual(now);
  for (const p of now) {
    expect(p.alpha).toBeGreaterThanOrEqual(0);
    expect(p.alpha).toBeLessThanOrEqual(1);
    expect(p.r).toBeGreaterThan(0);
    expect(p.x).toBeGreaterThan(-50);
    expect(p.x).toBeLessThan(110);
  }
  expect(sparks(cells, 3500, 50)).toEqual([]);
  expect(sparks([], 1500, 50)).toEqual([]);
});

test('drawing stops soon after the last word', () => {
  expect(lively(cells, 5500)).toBe(true);
  expect(lively(cells, 5800)).toBe(false);
  expect(lively([], 0)).toBe(false);
});

test('the light goes out during a breath', () => {
  expect(headlight(cells, 1500)).toBe(1);
  expect(headlight(cells, 3000)).toBe(0);
  expect(headlight(cells, 2070)).toBeCloseTo(0.5);
});

test('white words shine in blue, others in their own color', () => {
  expect(shine('#ffffff')).toBe('#4db8ff');
  expect(shine('#ff9db0')).toBe('#ff9db0');
  expect(shine('rebeccapurple')).toBe('rebeccapurple');
});

test('the beat fades until the next one', () => {
  expect(pulse([], 500)).toBe(0);
  expect(pulse([1000, 1500], 500)).toBe(0);
  expect(pulse([1000, 1500], 1000)).toBe(1);
  expect(pulse([1000, 1500], 1400)).toBeLessThan(0.3);
  expect(pulse([1000, 1500], 1500)).toBe(1);
});

test('scenes can be chosen and never need a huge canvas', () => {
  for (const s of SCENES) {
    expect(BACKDROPS).toContain(s);
    expect(isScene(s)).toBe(true);
    expect(sceneWidth(s, 7680)).toBeLessThanOrEqual(960);
  }
  expect(isScene('video')).toBe(false);
});
