import { describe, expect, it } from 'vitest';
import type { Member, QueueItem, Room } from '@/lib/api/types';
import { opensStage, stageOn, startsNow, waitsForStage } from './start';

const mem = (kind: Member['kind'], connected = true) => ({ id: kind, kind, connected }) as Member,
  song = { song: { id: 'x' } } as QueueItem;
const mk = (members: Member[], o: Partial<Room> = {}) =>
  ({ members, current: null, queue: [], ...o }) as unknown as Room;

describe('adding a song opens a stage here', () => {
  it('only when no stage is connected', () => {
    expect(opensStage(mk([mem('remote')]), true)).toBe(true);
    expect(opensStage(mk([mem('remote'), mem('stage')]), true)).toBe(false);
    expect(opensStage(mk([mem('stage')], { current: song }), true)).toBe(false);
    expect(opensStage(mk([mem('singer')], { current: song }), true)).toBe(false);
  });
  it('also when songs were left behind without a stage', () => {
    expect(opensStage(mk([mem('remote')], { current: song }), true)).toBe(true);
    expect(opensStage(mk([mem('stage', false)], { queue: [song] }), true)).toBe(true);
    expect(opensStage(mk([mem('remote')], { current: song }), false)).toBe(false);
  });
  it('a song that waits for a stage is not requested twice', () => {
    const r = mk([mem('remote')], { current: song, phase: 'ready' });
    expect(waitsForStage(r, true, 'x')).toBe(true);
    expect(waitsForStage(r, true, 'y')).toBe(false);
    expect(waitsForStage(r, false, 'x')).toBe(false);
    expect(waitsForStage({ ...r, phase: 'singing' }, true, 'x')).toBe(false);
    expect(waitsForStage({ ...r, members: [mem('stage')] }, true, 'x')).toBe(false);
  });
  it('never on a phone', () => expect(opensStage(mk([mem('remote')]), false)).toBe(false));
  it('a stage that lost its connection does not count', () => {
    const r = mk([mem('stage', false)]);
    expect(stageOn(r)).toBe(false);
    expect(opensStage(r, true)).toBe(true);
  });
  it('online singers each open their own stage', () =>
    expect(opensStage(mk([mem('singer')]), true)).toBe(true));
  it('the button says start only when singing starts at once', () => {
    expect(startsNow(mk([mem('remote')]), true)).toBe(true);
    expect(startsNow(mk([mem('remote')]), false)).toBe(false);
    expect(startsNow(mk([mem('stage')]), false)).toBe(true);
    expect(startsNow(mk([mem('stage')], { queue: [song] }), true)).toBe(false);
  });
});
