using System;
using System.IO;
using System.Reflection;

namespace Frankenrace;

internal static class DumpIl {
    private static void Main(string[] args) {
        var outDir = args.Length > 0 ? args[0] : "build";
        Directory.CreateDirectory(outDir);
        var method = typeof(PitCrew).GetMethod("Advance", BindingFlags.Public | BindingFlags.Static)!;
        var il = method.GetMethodBody()!.GetILAsByteArray()!;
        File.WriteAllBytes(Path.Combine(outDir, "pit.il"), il);
    }
}
