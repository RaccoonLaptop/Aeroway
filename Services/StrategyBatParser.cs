using System.Text;

namespace Aeroway.Services;

public static class StrategyBatParser
{
    public const string Winws2Executable = "winws2.exe";
    public const string WinwsExecutable = "winws.exe";

    private static readonly string[] ArgsWithValue = ["sni", "host", "altorder"];

    public static string ResolveExecutable(string batText)
    {
        if (batText.Contains(Winws2Executable, StringComparison.OrdinalIgnoreCase))
            return Winws2Executable;
        if (batText.Contains(WinwsExecutable, StringComparison.OrdinalIgnoreCase))
            return WinwsExecutable;
        return Winws2Executable;
    }

    public static string Parse(ZapretPaths paths, string batFileName)
    {
        var batPath = Path.Combine(paths.Root, batFileName);
        if (!File.Exists(batPath))
            return "";

        var gf = ServiceSettingsService.ReadGameFilter(paths.Utils);
        var youtube = YoutubeWsSettings.Expand(
            YoutubeWsSettings.ReadMode(paths.Utils),
            Path.Combine(paths.Root, "lua"));
        var binPath = paths.Bin.TrimEnd('\\') + "\\";
        var listsPath = paths.Lists.TrimEnd('\\') + "\\";
        var luaPath = Path.Combine(paths.Root, "lua").TrimEnd('\\') + "\\";
        var capture = false;
        var mergeArgs = 0;
        var result = new StringBuilder();

        foreach (var rawLine in File.ReadLines(batPath))
        {
            var line = rawLine.Replace('!', '\u0001');
            if (TryStripEnginePrefix(line, out var stripped))
            {
                capture = true;
                line = stripped;
            }
            else if (!capture)
            {
                continue;
            }

            line = line
                .Replace("%YoutubeWSOptions%", youtube.Options, StringComparison.OrdinalIgnoreCase)
                .Replace("%YoutubeWSProfile%", youtube.Profile, StringComparison.OrdinalIgnoreCase);

            if (string.IsNullOrWhiteSpace(line))
                continue;

            foreach (var token in SplitArgs(line))
            {
                if (token == "^")
                    continue;

                var arg = token;
                if (arg.StartsWith("--", StringComparison.Ordinal) && mergeArgs != 0)
                    mergeArgs = 0;

                var a = arg
                    .Replace("%GameFilterTCP%", gf.ResolvedTcp, StringComparison.OrdinalIgnoreCase)
                    .Replace("%GameFilterUDP%", gf.ResolvedUdp, StringComparison.OrdinalIgnoreCase)
                    .Replace("%GameFilter%", gf.ResolvedFilter, StringComparison.OrdinalIgnoreCase)
                    .Replace("%BIN%", binPath, StringComparison.OrdinalIgnoreCase)
                    .Replace("%LISTS%", listsPath, StringComparison.OrdinalIgnoreCase)
                    .Replace("%LUA%", luaPath, StringComparison.OrdinalIgnoreCase);

                if (a.Length >= 2 && a.StartsWith('"') && a.EndsWith('"'))
                {
                    var inner = a[1..^1];
                    a = inner.Contains(':') ? $"\"{inner}\""
                        : inner.StartsWith('@') ? $"\"{Path.Combine(paths.Root, inner[1..])}\""
                        : $"\"{inner}\"";
                }

                if (mergeArgs == 1)
                    result.Append(',').Append(a);
                else if (mergeArgs == 3)
                {
                    result.Append('=').Append(a);
                    mergeArgs = 1;
                }
                else
                    result.Append(' ').Append(a);

                if (a.StartsWith("--", StringComparison.Ordinal))
                    mergeArgs = 2;
                else if (mergeArgs >= 1)
                {
                    if (mergeArgs == 2)
                        mergeArgs = 1;

                    foreach (var v in ArgsWithValue)
                    {
                        if (string.Equals(arg, v, StringComparison.OrdinalIgnoreCase))
                        {
                            mergeArgs = 3;
                            break;
                        }
                    }
                }
            }
        }

        return result.ToString().Replace('\u0001', '!').Trim();
    }

    private static bool TryStripEnginePrefix(string line, out string stripped)
    {
        stripped = line;
        foreach (var exe in new[] { Winws2Executable, WinwsExecutable })
        {
            var index = line.IndexOf(exe, StringComparison.OrdinalIgnoreCase);
            if (index < 0)
                continue;

            stripped = line[(index + exe.Length)..].TrimStart(' ', '"', '\'');
            return true;
        }

        return false;
    }

    private static IEnumerable<string> SplitArgs(string line)
    {
        var current = new StringBuilder();
        var inQuotes = false;
        foreach (var ch in line)
        {
            if (ch == '"')
            {
                inQuotes = !inQuotes;
                current.Append(ch);
                continue;
            }

            if (!inQuotes && char.IsWhiteSpace(ch))
            {
                if (current.Length > 0)
                {
                    yield return current.ToString();
                    current.Clear();
                }

                continue;
            }

            current.Append(ch);
        }

        if (current.Length > 0)
            yield return current.ToString();
    }
}
