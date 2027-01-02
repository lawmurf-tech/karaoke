using MediaBrowser.Common.Configuration;
using MediaBrowser.Common.Plugins;
using MediaBrowser.Controller;
using MediaBrowser.Controller.Plugins;
using MediaBrowser.Model.Plugins;
using MediaBrowser.Model.Serialization;
using Microsoft.Extensions.DependencyInjection;

namespace Jellyfin.Plugin.KaraokeAnything;

/// <summary>Where the karaoke server is.</summary>
public class PluginConfiguration : BasePluginConfiguration
{
    /// <summary>Gets or sets the address as Jellyfin itself reaches it.</summary>
    public string ServerUrl { get; set; } = string.Empty;

    /// <summary>Gets or sets the read-only API token.</summary>
    public string Token { get; set; } = string.Empty;

    /// <summary>Gets or sets a value indicating whether songs become videos in a library.</summary>
    public bool MakeVideos { get; set; }

    /// <summary>Gets or sets the folder of the videos. Empty is the data folder of Jellyfin.</summary>
    public string VideoFolder { get; set; } = string.Empty;

    /// <summary>Gets or sets what is behind the lyrics: video, cover or black.</summary>
    public string VideoBackground { get; set; } = "video";
}

/// <summary>Karaoke Anything in Jellyfin.</summary>
public class Plugin : BasePlugin<PluginConfiguration>, IHasWebPages
{
    /// <summary>Initializes a new instance of the <see cref="Plugin"/> class.</summary>
    /// <param name="paths">Application paths.</param>
    /// <param name="xml">Serializer.</param>
    public Plugin(IApplicationPaths paths, IXmlSerializer xml)
        : base(paths, xml)
    {
        Instance = this;
    }

    /// <summary>Gets the running plugin.</summary>
    public static Plugin? Instance { get; private set; }

    /// <inheritdoc />
    public override string Name => "Karaoke Anything";

    /// <inheritdoc />
    public override string Description => "Karaoke lyrics in the player, and a page to sing on.";

    /// <inheritdoc />
    public override Guid Id => Guid.Parse("8b0f4c5e-3a0d-4d1b-9b60-5f2f6f4b7a31");

    /// <inheritdoc />
    public IEnumerable<PluginPageInfo> GetPages() =>
    [
        new PluginPageInfo
        {
            Name = Name,
            EmbeddedResourcePath = $"{GetType().Namespace}.Web.config.html",
        },
    ];
}

/// <summary>Registers the services of the plugin.</summary>
public class ServiceRegistrator : IPluginServiceRegistrator
{
    /// <inheritdoc />
    public void RegisterServices(IServiceCollection serviceCollection, IServerApplicationHost applicationHost) =>
        serviceCollection.AddSingleton<KaraokeClient>();
}
