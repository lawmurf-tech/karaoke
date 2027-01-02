import { toast } from '@/lib/state/toast.svelte';
import { t } from '@/lib/i18n';

/** The parts of the Presentation API used here; TypeScript does not ship types for it. */
type Connection = EventTarget & { state: string; terminate(): void };
type Request = { start(): Promise<Connection> };
type RequestClass = new (urls: string[]) => Request;

/**
 * The browser opens the stage in a hidden tab and streams it to the TV. Chrome accepts plain HTTP
 * only for this computer itself, and the hidden tab does not trust a certificate that the host
 * made, so only `localhost` works.
 */
export const canPresent = (
  at: Pick<Location, 'hostname'>,
  has: boolean = 'PresentationRequest' in globalThis,
) => has && ['localhost', '127.0.0.1', '[::1]'].includes(at.hostname);

/** What to say when casting did not start; null when the person closed the picker. */
export const castError = (e: unknown): 'none' | 'failed' | null => {
  const name = (e as { name?: string } | null)?.name;
  if (name === 'NotAllowedError' || name === 'AbortError') return null;
  return name === 'NotFoundError' ? 'none' : 'failed';
};

class Tv {
  on = $state(false);
  busy = $state(false);
  private link: Connection | null = null;

  /** Must be called directly from a click. Returns whether the TV now shows the stage. */
  async start(): Promise<boolean> {
    if (this.busy || this.on) return this.on;
    this.busy = true;
    try {
      const Ask = (globalThis as unknown as { PresentationRequest: RequestClass })
          .PresentationRequest,
        c = await new Ask([new URL('/stage', location.href).href]).start();
      this.link = c;
      this.on = true;
      const over = () => {
        if (this.link !== c) return;
        this.link = null;
        this.on = false;
      };
      c.addEventListener('close', over);
      c.addEventListener('terminate', over);
      if (c.state === 'closed' || c.state === 'terminated') over();
    } catch (e) {
      const why = castError(e);
      if (why) toast(t(`stage.tv.${why}`), 'bad');
      if (why === 'failed') console.warn('[tv]', e);
    } finally {
      this.busy = false;
    }
    return this.on;
  }
  stop() {
    this.link?.terminate();
    this.link = null;
    this.on = false;
  }
}
export const tv = new Tv();
