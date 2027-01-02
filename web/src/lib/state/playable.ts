type Info = { secure_urls: string[] } | null | undefined;
const host = (u: string) => {
  try {
    return new URL(u).hostname;
  } catch {
    return '';
  }
};
/**
 * Browsers have no audio engine on plain HTTP pages, except on the host computer itself. These are
 * the addresses of the same page where songs can be played: `here` when this is the host computer,
 * `secure` for every other device. The address already in use comes first, because it is known to
 * reach the host.
 */
export const playable = (
  info: Info,
  at: Pick<Location, 'hostname' | 'port'>,
  path: string,
): { here: string; secure: string | null } => {
  const all = info?.secure_urls.filter((u) => u.startsWith('https:')) ?? [],
    base = all.find((u) => host(u) === at.hostname) ?? all.find((u) => host(u) !== 'localhost');
  return {
    here: `http://localhost${at.port ? `:${at.port}` : ''}${path}`,
    secure: base ? new URL(path, base).href : null,
  };
};
