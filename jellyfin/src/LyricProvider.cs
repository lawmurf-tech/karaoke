using System.Globalization;
using System.Text;
using System.Text.RegularExpressions;
using MediaBrowser.Controller.Library;
using MediaBrowser.Controller.Lyrics;
using MediaBrowser.Model.Lyrics;
using MediaBrowser.Model.Providers;
using Microsoft.Extensions.Logging;

namespace Jellyfin.Plugin.KaraokeAnything;

/// <summary>Gives the lyrics of the karaoke server to Jellyfin.</summary>
public partial class LyricProvider(KaraokeClient karaoke, ILibraryManager library, ILogger<LyricProvider> logger) : ILyricProvider
{
    /// <summary>Another recording of a song has other times, which is worse than no lyrics.</summary>
    private const double SameRecordingMs = 3000;

    /// <summary>The name in the library settings of Jellyfin.</summary>
    internal const string ProviderName = "Karaoke Anything";

    /// <summary>LRC with a time for every word.</summary>
    internal const string Format = "elrc";

    /// <inheritdoc />
    public string Name => ProviderName;

    /// <inheritdoc />
    public async Task<IEnumerable<RemoteLyricInfo>> SearchAsync(LyricSearchRequest request, CancellationToken cancellationToken)
    {
        IReadOnlyList<Song> songs;
        try
        {
            songs = await karaoke.SongsAsync(cancellationToken).ConfigureAwait(false);
        }
        catch (Exception e) when (e is HttpRequestException or System.Text.Json.JsonException
            || (e is OperationCanceledException && !cancellationToken.IsCancellationRequested))
        {
            logger.LogWarning("The karaoke server cannot be read: {Message}", e.Message);
            return [];
        }

        var item = string.IsNullOrEmpty(request.MediaPath) ? null : library.FindByPath(request.MediaPath, false);
        var artists = (request.ArtistNames ?? []).Concat(request.AlbumArtistsNames ?? []).ToList();
        var length = request.Duration is { } ticks ? TimeSpan.FromTicks(ticks).TotalMilliseconds : (double?)null;
        var found = Match(songs, item?.Id, request.SongName, artists, length, request.IsAutomated);

        var results = new List<RemoteLyricInfo>();
        foreach (var song in found.Take(5))
        {
            if (await GetLyricsAsync(song.Id, cancellationToken).ConfigureAwait(false) is not { } lyrics)
            {
                continue;
            }

            results.Add(new RemoteLyricInfo
            {
                Id = song.Id,
                ProviderName = Name,
                Lyrics = lyrics,
                Metadata = new LyricMetadata
                {
                    Title = song.Title,
                    Artist = song.Artist,
                    Album = song.Album,
                    Length = TimeSpan.FromMilliseconds(song.DurationMs).Ticks,
                    IsSynced = true,
                },
            });
        }

        return results;
    }

    /// <inheritdoc />
    public async Task<LyricResponse?> GetLyricsAsync(string id, CancellationToken cancellationToken)
    {
        var lines = await karaoke.LyricsAsync(id, cancellationToken).ConfigureAwait(false);
        return lines.Count == 0 ? null : new LyricResponse
        {
            Format = Format,
            Stream = new MemoryStream(Encoding.UTF8.GetBytes(Write(lines))),
        };
    }

    /// <summary>Songs that were imported from this very file come first, then the same song by name.</summary>
    internal static IEnumerable<Song> Match(
        IReadOnlyList<Song> songs, Guid? item, string? title, IReadOnlyList<string> artists, double? lengthMs, bool automated)
    {
        if (item is { } id && id != Guid.Empty)
        {
            var end = "-" + id.ToString("N");
            var same = songs.Where(s => s.Source.Platform == "jellyfin"
                && (s.Source.ExternalId ?? string.Empty).EndsWith(end, StringComparison.OrdinalIgnoreCase)).ToList();
            if (same.Count > 0)
            {
                return same;
            }
        }

        var name = Plain(title);
        if (name.Length == 0)
        {
            return [];
        }

        var by = artists.Select(Plain).Where(a => a.Length > 0).ToList();
        double Off(Song s) => lengthMs is { } l ? Math.Abs(l - s.DurationMs) : 0;
        bool SameArtist(Song s)
        {
            var a = Plain(s.Artist);
            return a.Length > 0 && by.Any(b => a.Contains(b, StringComparison.Ordinal) || b.Contains(a, StringComparison.Ordinal));
        }

        // When a person searches, they choose from the list themselves.
        return songs
            .Where(s => Plain(s.Title) == name && (!automated || (lengthMs is not null && SameArtist(s) && Off(s) <= SameRecordingMs)))
            .OrderByDescending(SameArtist)
            .ThenBy(Off);
    }

    /// <summary>Without brackets, accents, punctuation and capitals.</summary>
    internal static string Plain(string? s)
    {
        s ??= string.Empty;
        var bare = Brackets().Replace(s, " ");
        var text = bare.Any(char.IsLetterOrDigit) ? bare : s;
        var kept = text.Normalize(NormalizationForm.FormKD).Where(char.IsLetterOrDigit).ToArray();
        return new string(kept).ToLowerInvariant();
    }

    /// <summary>Enhanced LRC: a time for every word.</summary>
    internal static string Write(IReadOnlyList<Line> lines)
    {
        var text = new StringBuilder();
        for (var i = 0; i < lines.Count; i++)
        {
            var line = lines[i];
            text.Append('[').Append(Clock(line.StartMs)).Append(']');
            foreach (var word in line.Tokens)
            {
                text.Append('<').Append(Clock(word.StartMs)).Append('>')
                    .Append(word.Text.ReplaceLineEndings(" ").Replace('<', '‹').Replace('>', '›').Replace('[', '(').Replace(']', ')'));
            }

            text.Append('<').Append(Clock(line.Tokens[^1].EndMs)).Append(">\n");
        }

        return text.ToString();
    }

    private static string Clock(long ms) =>
        string.Create(CultureInfo.InvariantCulture, $"{ms / 60000:00}:{ms / 1000 % 60:00}.{ms % 1000 / 10:00}");

    [GeneratedRegex(@"[(\[（【][^)\]）】]*[)\]）】]")]
    private static partial Regex Brackets();
}
