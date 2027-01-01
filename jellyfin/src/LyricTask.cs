using Jellyfin.Data.Enums;
using MediaBrowser.Controller.Entities;
using MediaBrowser.Controller.Entities.Audio;
using MediaBrowser.Controller.Library;
using MediaBrowser.Controller.Lyrics;
using MediaBrowser.Model.Entities;
using MediaBrowser.Model.Tasks;
using Microsoft.Extensions.Logging;

namespace Jellyfin.Plugin.KaraokeAnything;

/// <summary>
/// Adds karaoke lyrics to songs without any. Jellyfin's own task also finds them, but shows them
/// only after the next scan of the library.
/// </summary>
public class LyricTask(KaraokeClient karaoke, ILibraryManager library, ILyricManager lyrics, ILogger<LyricTask> logger) : IScheduledTask
{
    private const int ReportEvery = 500;

    /// <inheritdoc />
    public string Name => "Add karaoke lyrics";

    /// <inheritdoc />
    public string Key => "KaraokeAnythingLyrics";

    /// <inheritdoc />
    public string Description => "Gives songs without lyrics the ones from Karaoke Anything.";

    /// <inheritdoc />
    public string Category => "Library";

    /// <inheritdoc />
    public IEnumerable<TaskTriggerInfo> GetDefaultTriggers() =>
        [new TaskTriggerInfo { Type = TaskTriggerInfoType.IntervalTrigger, IntervalTicks = TimeSpan.FromHours(6).Ticks }];

    /// <inheritdoc />
    public async Task ExecuteAsync(IProgress<double> progress, CancellationToken cancellationToken)
    {
        var songs = await karaoke.SongsAsync(cancellationToken).ConfigureAwait(false);
        if (songs.Count == 0)
        {
            return;
        }

        var query = new InternalItemsQuery { IncludeItemTypes = [BaseItemKind.Audio], Recursive = true, IsVirtualItem = false };
        var ids = library.GetItemIds(query);
        var added = 0;
        for (var i = 0; i < ids.Count; i++)
        {
            cancellationToken.ThrowIfCancellationRequested();
            if (i % ReportEvery == 0)
            {
                progress.Report(100d * i / ids.Count);
            }

            if (library.GetItemById(ids[i]) is not Audio audio)
            {
                continue;
            }

            var length = audio.RunTimeTicks is { } ticks ? TimeSpan.FromTicks(ticks).TotalMilliseconds : (double?)null;
            var song = LyricProvider.Match(songs, audio.Id, audio.Name, [.. audio.Artists, .. audio.AlbumArtists], length, true).FirstOrDefault();
            if (song is null
                || library.GetLibraryOptions(audio).DisabledLyricFetchers.Contains(LyricProvider.ProviderName, StringComparer.OrdinalIgnoreCase)
                || audio.GetMediaStreams().Any(s => s.Type == MediaStreamType.Lyric))
            {
                continue;
            }

            try
            {
                var lines = await karaoke.LyricsAsync(song.Id, cancellationToken).ConfigureAwait(false);
                if (lines.Count > 0 && await lyrics.SaveLyricAsync(audio, LyricProvider.Format, LyricProvider.Write(lines)).ConfigureAwait(false) is not null)
                {
                    await audio.RefreshMetadata(cancellationToken).ConfigureAwait(false);
                    added++;
                }
            }
            catch (Exception e) when (e is not OperationCanceledException)
            {
                logger.LogWarning(e, "No karaoke lyrics for {Path}", audio.Path);
            }
        }

        progress.Report(100);
        logger.LogInformation("Added karaoke lyrics to {Count} songs", added);
    }
}
