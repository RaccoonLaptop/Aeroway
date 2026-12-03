using System.Text.RegularExpressions;
using Xunit;
using Aeroway.Services;

namespace Aeroway.Tests;

public class StrategyBatParserTests
{
    [Fact]
    public void Parse_substitutes_bin_lists_and_disabled_game_filter()
    {
        var root = Path.Combine(Path.GetTempPath(), "zapretui-parser-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(Path.Combine(root, "bin"));
        Directory.CreateDirectory(Path.Combine(root, "lists"));
        Directory.CreateDirectory(Path.Combine(root, "utils"));
        File.WriteAllText(Path.Combine(root, "service.bat"), "@echo off\r\n");
        File.WriteAllText(Path.Combine(root, "general.bat"),
            "start \"zapret\" /min \"%BIN%winws.exe\" --wf-tcp=80 --filter-udp=%GameFilterUDP% --hostlist=\"%LISTS%list-general.txt\"\r\n");

        try
        {
            var args = StrategyBatParser.Parse(new ZapretPaths(root), "general.bat");
            Assert.True(args.Contains("list-general.txt", StringComparison.OrdinalIgnoreCase), args);
            Assert.Contains("--filter-udp=12", args, StringComparison.OrdinalIgnoreCase);
            Assert.Contains("--wf-tcp=80", args, StringComparison.OrdinalIgnoreCase);
            Assert.DoesNotContain("%BIN%", args, StringComparison.OrdinalIgnoreCase);
            Assert.DoesNotContain("%LISTS%", args, StringComparison.OrdinalIgnoreCase);
            Assert.DoesNotContain("%GameFilterUDP%", args, StringComparison.OrdinalIgnoreCase);
        }
        finally
        {
            Directory.Delete(root, true);
        }
    }

    [Fact]
    public void Parse_returns_empty_when_strategy_file_is_missing()
    {
        var root = Path.Combine(Path.GetTempPath(), "zapretui-parser-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(Path.Combine(root, "bin"));
        File.WriteAllText(Path.Combine(root, "service.bat"), "@echo off\r\n");

        try
        {
            Assert.Equal("", StrategyBatParser.Parse(new ZapretPaths(root), "missing.bat"));
        }
        finally
        {
            Directory.Delete(root, true);
        }
    }

    [Fact]
    public void Flowseal_2_strategy_expands_winws2_lua_and_default_youtube_ws()
    {
        var root = RepoRoot();
        var paths = new ZapretPaths(Path.Combine(root, "packaging", "zapret"));
        Assert.Equal("2.0.0", paths.GetLocalVersion());

        var general = File.ReadAllText(Path.Combine(paths.Root, "general.bat"));
        Assert.Equal("winws2.exe", StrategyBatParser.ResolveExecutable(general));

        var args = StrategyBatParser.Parse(paths, "general.bat");
        Assert.Contains("--wf-tcp-out=80,443,2053,2083,2087,2096,8443,12", args, StringComparison.Ordinal);
        Assert.Contains("blobs.lua", args, StringComparison.OrdinalIgnoreCase);
        Assert.Contains("zapret-antidpi.lua", args, StringComparison.OrdinalIgnoreCase);
        Assert.Contains("--name=GooglevideoWS", args, StringComparison.Ordinal);
        Assert.Contains("wssize-compensate.lua", args, StringComparison.OrdinalIgnoreCase);
        Assert.DoesNotContain("%LUA%", args, StringComparison.OrdinalIgnoreCase);
        Assert.DoesNotContain("%YoutubeWS", args, StringComparison.OrdinalIgnoreCase);
        Assert.DoesNotContain("%GameFilter", args, StringComparison.OrdinalIgnoreCase);
    }

    [Fact]
    public void Disabled_youtube_ws_omits_the_googlevideo_profile()
    {
        var root = Path.Combine(Path.GetTempPath(), "zapretui-parser-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(Path.Combine(root, "bin"));
        Directory.CreateDirectory(Path.Combine(root, "lists"));
        Directory.CreateDirectory(Path.Combine(root, "utils"));
        Directory.CreateDirectory(Path.Combine(root, "lua"));
        File.WriteAllText(Path.Combine(root, "utils", "youtube_ws.enabled"), "mode=disabled\r\n");
        File.WriteAllText(Path.Combine(root, "general.bat"),
            "start \"zapret\" /min \"%BIN%winws2.exe\" --wf-tcp-out=80,%GameFilterTCP% %YoutubeWSOptions% ^\r\n%YoutubeWSProfile% ^\r\n--lua-init=@\"%LUA%blobs.lua\"\r\n");

        try
        {
            var args = StrategyBatParser.Parse(new ZapretPaths(root), "general.bat");
            Assert.Contains("--wf-tcp-out=80,12", args, StringComparison.Ordinal);
            Assert.Contains("blobs.lua", args, StringComparison.OrdinalIgnoreCase);
            Assert.DoesNotContain("GooglevideoWS", args, StringComparison.Ordinal);
            Assert.DoesNotContain("wssize", args, StringComparison.OrdinalIgnoreCase);
        }
        finally
        {
            Directory.Delete(root, true);
        }
    }

    [Fact]
    public void Niko_strategy_stays_on_winws_and_references_only_shipped_bins()
    {
        var root = RepoRoot();
        var batPath = Path.Combine(root, "packaging", "strategies", "Niko_ALT11.bat");
        var bat = File.ReadAllText(batPath);
        Assert.Contains("авторский конфиг Niko", bat, StringComparison.Ordinal);
        Assert.Contains("%BIN%winws.exe", bat, StringComparison.OrdinalIgnoreCase);
        Assert.Contains("--dpi-desync=", bat, StringComparison.Ordinal);
        Assert.DoesNotContain("winws2.exe", bat, StringComparison.OrdinalIgnoreCase);
        Assert.DoesNotContain("--lua-desync", bat, StringComparison.OrdinalIgnoreCase);
        Assert.Equal("winws.exe", StrategyBatParser.ResolveExecutable(bat));

        var bins = Regex.Matches(bat, @"%BIN%(?<name>[^""\s%]+\.bin)")
            .Select(match => match.Groups["name"].Value)
            .Distinct(StringComparer.OrdinalIgnoreCase)
            .ToList();

        Assert.NotEmpty(bins);
        Assert.DoesNotContain(bins, name => name.Contains("dbankcloud", StringComparison.OrdinalIgnoreCase));
        foreach (var name in bins)
            Assert.True(File.Exists(Path.Combine(root, "packaging", "zapret", "bin", name)), name);
        Assert.True(File.Exists(Path.Combine(root, "packaging", "zapret", "bin", "winws.exe")));
        Assert.True(File.Exists(Path.Combine(root, "packaging", "zapret", "bin", "winws2.exe")));
    }

    private static string RepoRoot()
    {
        var dir = new DirectoryInfo(AppContext.BaseDirectory);
        while (dir is not null && !File.Exists(Path.Combine(dir.FullName, "Aeroway.csproj")))
            dir = dir.Parent;
        Assert.NotNull(dir);
        return dir!.FullName;
    }
}
