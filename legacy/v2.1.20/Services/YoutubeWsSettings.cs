namespace Aeroway.Services;

/// <summary>
/// Режимы YouTube WS из service.bat Flowseal 2.0.0.
/// Файл отсутствует — действует режим по умолчанию ws-disorder.
/// </summary>
public static class YoutubeWsSettings
{
    public const string FileName = "youtube_ws.enabled";
    public const string DefaultMode = "ws-disorder";

    public static readonly string[] Modes = ["disabled", "ws-fake", "ws-disorder", "ws-disorder2"];

    public static string ReadMode(string utilsDir)
    {
        var flag = Path.Combine(utilsDir, FileName);
        if (!File.Exists(flag))
            return DefaultMode;

        foreach (var raw in File.ReadLines(flag))
        {
            var line = raw.Trim();
            const string prefix = "mode=";
            if (!line.StartsWith(prefix, StringComparison.OrdinalIgnoreCase))
                continue;

            var mode = line[prefix.Length..].Trim().ToLowerInvariant();
            if (IsKnown(mode))
                return mode;
        }

        return DefaultMode;
    }

    public static void WriteMode(string utilsDir, string mode)
    {
        var normalized = Normalize(mode);
        Directory.CreateDirectory(utilsDir);
        File.WriteAllText(
            Path.Combine(utilsDir, FileName),
            "mode=" + normalized + Environment.NewLine);
    }

    public static bool IsKnown(string? mode) =>
        Modes.Contains(mode?.Trim(), StringComparer.OrdinalIgnoreCase);

    public static string Normalize(string? mode)
    {
        var value = mode?.Trim().ToLowerInvariant() ?? "";
        return IsKnown(value) ? value : throw new ArgumentException($"Unknown YouTube WS mode: {mode}", nameof(mode));
    }

    /// <summary>
    /// Подставляет %YoutubeWSOptions% и %YoutubeWSProfile% так же, как :youtube_ws_status.
    /// Пути Lua абсолютные: Aeroway запускает процесс с полными аргументами, а не через cmd.
    /// </summary>
    public static (string Options, string Profile) Expand(string? mode, string luaDirectory)
    {
        var normalized = IsKnown(mode) ? mode!.Trim().ToLowerInvariant() : DefaultMode;
        if (normalized == "disabled")
            return ("", "");

        var actions = normalized switch
        {
            "ws-fake" => "--lua-desync=fake:blob=gz:tcp_seq=-10000:tcp_ack=-66000:ip_id=zero:repeats=5 --lua-desync=multidisorder:pos=1,midsld:ip_id=zero",
            "ws-disorder2" => "--lua-desync=multidisorder:pos=1,sld+2,midsld+2,endhost-3:ip_id=zero",
            _ => "--lua-desync=multidisorder:pos=1,midsld-1:ip_id=zero"
        };
        var extra = normalized == "ws-fake" ? "--blob=gz:0x00000000" : "";
        var compensate = Quote(Path.Combine(luaDirectory, "wssize-compensate.lua"));
        var retry = Quote(Path.Combine(luaDirectory, "wssize-retry.lua"));
        var options = $"--wf-tcp-empty=1 --ipcache-hostname=1 --lua-init=@{compensate} --lua-init=@{retry}";
        if (extra.Length > 0)
            options += " " + extra;

        var profile =
            "--name=GooglevideoWS --filter-tcp=443 --hostlist-domains=googlevideo.com --payload=all " +
            "--in-range=-s1 --lua-desync=wssize_first_retry --lua-desync=wssize_compensate --in-range=x " +
            "--lua-desync=wssize:wsize=1:scale=1 --payload=tls_client_hello " +
            actions + " --new";
        return (options, profile);
    }

    private static string Quote(string path) => "\"" + path + "\"";
}
