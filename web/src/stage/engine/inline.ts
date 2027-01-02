/**
 * Browsers offer AudioWorklet only on HTTPS pages and on the host computer itself. On every other
 * address, for example `http://192.168.1.20:7800` on a TV or tablet, the same processors run on the
 * page's own thread. Sound is made a little ahead and scheduled piece by piece, which survives a
 * slow frame; a ScriptProcessorNode would drop single blocks whenever both threads meet.
 */
type Processor = {
  process(inputs: Float32Array[][], outputs: Float32Array[][]): boolean;
  port: MessagePort;
};
type ProcessorClass = new (o?: unknown) => Processor;
/** What the engine uses of an AudioWorkletNode. */
export type ProcessorNode = AudioNode & {
  readonly port: MessagePort;
  onprocessorerror: ((e: never) => unknown) | null;
};
type Inline = AudioNode & {
  port: MessagePort;
  onprocessorerror: ((e: never) => unknown) | null;
};
const BLOCK = 128,
  /** One scheduled piece, about 21 ms at 48 kHz. */
  PIECE = 1024,
  /** Seconds of sound kept ready. Pausing or changing the key is heard this much later. */
  AHEAD = 0.16,
  /** Buffer of recorded sound, which has no such way around it. */
  SIZE = 2048;

const made = new Map<string, ProcessorClass>();
let loading: Promise<unknown> | null = null,
  given: MessagePort | null = null;

/** The globals of an audio thread, as far as the processors use them. */
function scope(rate: number) {
  const g = globalThis as unknown as Record<string, unknown>;
  const ports = new WeakMap<object, MessagePort>();
  g.sampleRate = rate;
  g.currentFrame = 0;
  g.registerProcessor = (name: string, c: ProcessorClass) => made.set(name, c);
  g.AudioWorkletProcessor = class {
    constructor() {
      ports.set(this, given!);
    }
    // On the prototype as in the browser: the player overrides it and reads `super.port`.
    get port() {
      return ports.get(this)!;
    }
  };
}

/** Load the processors: into the audio thread, or into this page when the browser refuses. */
export async function loadProcessors(ctx: AudioContext, url: string): Promise<void> {
  // Missing on insecure pages, although the type says it is always there.
  if (ctx.audioWorklet as AudioWorklet | undefined) return ctx.audioWorklet.addModule(url);
  loading ??= (scope(ctx.sampleRate), import('./player.worklet'));
  await loading;
}

export function processorNode(
  ctx: AudioContext,
  name: string,
  o: AudioWorkletNodeOptions,
): ProcessorNode {
  if (ctx.audioWorklet as AudioWorklet | undefined) return new AudioWorkletNode(ctx, name, o);
  const Made = made.get(name);
  if (!Made) throw new Error(`${name} is not loaded`);
  const { port1, port2 } = new MessageChannel();
  given = port2;
  const p = new Made(o);
  given = null;
  return o.numberOfInputs ? recorder(ctx, name, p, port1) : source(ctx, name, p, port1);
}
const time = globalThis as unknown as { currentFrame: number };
const wrap = (node: AudioNode, port: MessagePort) =>
  Object.assign(node, { port, onprocessorerror: null }) as unknown as Inline;
const failed = (it: Inline, name: string, e: unknown) => {
  console.error('[stage] processor', name, e);
  it.onprocessorerror?.(new Event('processorerror') as never);
};

/** Makes sound: pieces are rendered ahead and start exactly where the last one ends. */
function source(ctx: AudioContext, name: string, p: Processor, port: MessagePort): Inline {
  const out = ctx.createGain(),
    it = wrap(out, port),
    rate = ctx.sampleRate;
  let next = -1;
  const pump = () => {
    if (ctx.state === 'closed') return clearInterval(id);
    const now = ctx.currentTime * rate;
    // First piece, or the page hung for longer than what was ready.
    if (next < now) next = Math.ceil(now / BLOCK + 4) * BLOCK;
    try {
      while (next < now + AHEAD * rate) {
        const b = ctx.createBuffer(2, PIECE, rate),
          l = b.getChannelData(0),
          r = b.getChannelData(1);
        for (let at = 0; at < PIECE; at += BLOCK) {
          time.currentFrame = next + at;
          p.process([], [[l.subarray(at, at + BLOCK), r.subarray(at, at + BLOCK)]]);
        }
        const s = ctx.createBufferSource();
        s.buffer = b;
        s.connect(out);
        s.start(next / rate);
        next += PIECE;
      }
      // Messages arrive in between, and the player answers them with the time of its next block.
      time.currentFrame = next;
    } catch (e) {
      clearInterval(id);
      failed(it, name, e);
    }
  };
  const id = setInterval(pump, 20);
  return it;
}

/** Takes recorded sound, for example of a phone that is used as the microphone. */
function recorder(ctx: AudioContext, name: string, p: Processor, port: MessagePort): Inline {
  // The browser skips the node entirely without an output, so it has a silent one.
  const node = ctx.createScriptProcessor(SIZE, 1, 1),
    it = wrap(node, port);
  node.onaudioprocess = (e) => {
    const input = e.inputBuffer.getChannelData(0),
      before = time.currentFrame,
      // Heard two buffers before the output that belongs to this call.
      from = Math.round(e.playbackTime * ctx.sampleRate) - 2 * SIZE;
    try {
      for (let at = 0; at < SIZE; at += BLOCK) {
        time.currentFrame = from + at;
        if (p.process([[input.subarray(at, at + BLOCK)]], [])) continue;
        node.onaudioprocess = null;
        node.disconnect();
        break;
      }
    } catch (err) {
      node.onaudioprocess = null;
      failed(it, name, err);
    } finally {
      time.currentFrame = before;
    }
  };
  node.connect(ctx.destination);
  return it;
}
