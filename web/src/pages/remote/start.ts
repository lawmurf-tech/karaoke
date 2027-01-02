import type { Room } from '@/lib/api/types';

type R = Pick<Room, 'members' | 'current' | 'queue' | 'phase'> | null;
/**
 * A main screen is connected in the room. Singers in an online room each open their own stage,
 * which does not count.
 */
export const stageOn = (r: R) => !!r?.members.some((m) => m.connected && m.kind === 'stage');
/** No song is playing and none is queued. */
export const idle = (r: R) => !r?.current && !r?.queue.length;
/**
 * Songs are left in a room where no stage is open, for example because its tab was closed. Nothing
 * can be heard until somebody opens one, and adding more songs does not change that.
 */
export const stranded = (r: R) =>
  !idle(r) && !r!.members.some((m) => m.connected && (m.kind === 'stage' || m.kind === 'singer'));
/**
 * Whether this device should open the stage after requesting a song. Not when a main screen already
 * exists, otherwise the same song would play twice. Phones are only remotes.
 */
export const opensStage = (r: R, wide: boolean) => wide && !stageOn(r) && (idle(r) || stranded(r));
/** The song is already waiting for a stage, so it only needs one and not a second request. */
export const waitsForStage = (r: R, wide: boolean, song: string) =>
  wide && stranded(r) && r!.phase === 'ready' && r!.current?.song.id === song;
/**
 * Pressing starts singing right away instead of adding to the queue. Decides whether the button
 * reads "Start singing" or "Request".
 */
export const startsNow = (r: R, wide: boolean) => idle(r) && (stageOn(r) || wide);
