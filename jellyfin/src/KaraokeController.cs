using System.Text.RegularExpressions;
using Microsoft.AspNetCore.Authorization;
using Microsoft.AspNetCore.Http;
using Microsoft.AspNetCore.Mvc;

namespace Jellyfin.Plugin.KaraokeAnything;

/// <summary>The karaoke page, and what it needs from the karaoke server. Only reads.</summary>
[ApiController]
[Route("Karaoke")]
[Authorize]
public partial class KaraokeController(KaraokeClient karaoke) : ControllerBase
{
    /// <summary>The page itself holds no data, so it can be opened before signing in.</summary>
    /// <returns>HTML.</returns>
    [HttpGet]
    [AllowAnonymous]
    public ActionResult Page()
    {
        Response.Headers.CacheControl = "no-cache";
        return File(GetType().Assembly.GetManifestResourceStream($"{GetType().Namespace}.Web.karaoke.html")!, "text/html; charset=utf-8");
    }

    /// <summary>Songs that can be sung.</summary>
    /// <param name="cancel">Cancellation.</param>
    /// <returns>Names, lengths and whether there is a cover.</returns>
    [HttpGet("Songs")]
    public async Task<ActionResult> Songs(CancellationToken cancel)
    {
        if (!KaraokeClient.IsConfigured)
        {
            return StatusCode(StatusCodes.Status503ServiceUnavailable);
        }

        return await Try(async () =>
        {
            var songs = await karaoke.SongsAsync(cancel).ConfigureAwait(false);
            return new JsonResult(songs.Select(s => new
            {
                id = s.Id,
                title = s.Title,
                artist = s.Artist,
                ms = s.DurationMs,
                color = s.Color,
                cover = s.Cover is not null,
                vocals = Singer(s) is not null,
            }));
        }).ConfigureAwait(false);
    }

    /// <summary>Lyrics with a time for every word.</summary>
    /// <param name="id">Song.</param>
    /// <param name="cancel">Cancellation.</param>
    /// <returns>Lines.</returns>
    [HttpGet("Songs/{id}/Lyrics")]
    public async Task<ActionResult> Lyrics(string id, CancellationToken cancel)
    {
        if (!SongId().IsMatch(id))
        {
            return NotFound();
        }

        return await Try(async () =>
        {
            var lines = await karaoke.LyricsAsync(id, cancel).ConfigureAwait(false);
            return new JsonResult(lines.Select(l => new
            {
                start = l.StartMs,
                end = l.EndMs,
                part = l.Part,
                words = l.Tokens.Select(t => new { text = t.Text, start = t.StartMs, end = t.EndMs, ruby = t.Ruby }),
            }));
        }).ConfigureAwait(false);
    }

    /// <summary>The cover, the music without vocals, or the vocals.</summary>
    /// <param name="id">Song.</param>
    /// <param name="kind">cover, instrumental or vocals.</param>
    /// <param name="cancel">Cancellation.</param>
    /// <returns>The file, or the part of it the browser asked for.</returns>
    [HttpGet("Songs/{id}/File/{kind}")]
    public async Task<ActionResult> Media(string id, string kind, CancellationToken cancel)
    {
        return await Try(async () =>
        {
            var song = (await karaoke.SongsAsync(cancel).ConfigureAwait(false)).FirstOrDefault(s => s.Id == id);
            // A song with only the original has no track without vocals.
            var file = kind switch
            {
                "cover" => song?.Cover,
                "instrumental" => song?.Stems.GetValueOrDefault("instrumental") ?? song?.Stems.GetValueOrDefault("original"),
                "vocals" => song is null ? null : Singer(song),
                _ => null,
            };
            if (song is null || file is null)
            {
                return NotFound();
            }

            using var answer = await karaoke.SendAsync(
                $"songs/{Uri.EscapeDataString(song.Id)}/files/{Uri.EscapeDataString(file.Path)}", Request.Headers.Range, cancel).ConfigureAwait(false);
            if (!answer.IsSuccessStatusCode && answer.StatusCode != System.Net.HttpStatusCode.RequestedRangeNotSatisfiable)
            {
                return StatusCode(StatusCodes.Status502BadGateway);
            }

            Response.StatusCode = (int)answer.StatusCode;
            Response.ContentType = answer.Content.Headers.ContentType?.ToString();
            Response.ContentLength = answer.Content.Headers.ContentLength;
            Response.Headers.AcceptRanges = "bytes";
            Response.Headers.CacheControl = "private, max-age=3600";
            if (answer.Content.Headers.ContentRange is { } range)
            {
                Response.Headers.ContentRange = range.ToString();
            }

            await answer.Content.CopyToAsync(Response.Body, cancel).ConfigureAwait(false);
            return new EmptyResult();
        }).ConfigureAwait(false);
    }

    /// <summary>Most songs have the lead without the backing vocals, older ones only both together.</summary>
    private static Asset? Singer(Song s) => s.Stems.GetValueOrDefault("lead") ?? s.Stems.GetValueOrDefault("vocals");

    private async Task<ActionResult> Try(Func<Task<ActionResult>> work)
    {
        try
        {
            return await work().ConfigureAwait(false);
        }
        catch (OperationCanceledException) when (HttpContext.RequestAborted.IsCancellationRequested)
        {
            // The browser skips or stops loading all the time.
            return new EmptyResult();
        }
        catch (Exception e) when (!Response.HasStarted && !HttpContext.RequestAborted.IsCancellationRequested
            && (e is HttpRequestException or System.Text.Json.JsonException or OperationCanceledException))
        {
            // Jellyfin's own 401 would sign the person out, so a refused token is also a 502.
            return StatusCode(StatusCodes.Status502BadGateway);
        }
    }

    [GeneratedRegex("^[A-Za-z0-9_-]{1,64}$")]
    private static partial Regex SongId();
}
