using System.Diagnostics;

namespace Aeroway.Services;

/// <summary>
/// Flowseal 2.0.0 запускает winws2.exe. Авторская стратегия Niko_ALT11.bat
/// по-прежнему запускает winws.exe из прежней поставки.
/// </summary>
public static class BypassProcess
{
    public static readonly string[] Names = ["winws2", "winws"];

    public static bool IsRunning()
    {
        foreach (var name in Names)
        {
            if (Process.GetProcessesByName(name).Length > 0)
                return true;
        }

        return false;
    }

    public static IEnumerable<Process> Enumerate()
    {
        foreach (var name in Names)
        {
            Process[] found;
            try
            {
                found = Process.GetProcessesByName(name);
            }
            catch
            {
                continue;
            }

            foreach (var process in found)
                yield return process;
        }
    }
}
