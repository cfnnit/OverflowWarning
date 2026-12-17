using System.Text;

namespace Mugimido;

/// <summary>
/// mugimido.ini editor that keeps comments, blank lines, unknown keys and their order.
/// Parsing matches the DLL: text after '#' is a comment, key and value are trimmed, last occurrence wins.
/// </summary>
internal sealed class IniFile
{
    private readonly List<string> _lines;
    private readonly string _newline;

    private IniFile(List<string> lines, string newline)
    {
        _lines = lines;
        _newline = newline;
    }

    public IReadOnlyList<string> Lines => _lines;

    public static IniFile Load(string path)
    {
        if (!File.Exists(path)) return new IniFile(new List<string>(), "\r\n");
        var text = File.ReadAllText(path, new UTF8Encoding(false));
        if (text.Length > 0 && text[0] == '\uFEFF') text = text[1..];
        return Parse(text);
    }

    public static IniFile Parse(string text)
    {
        var newline = text.Contains("\r\n") ? "\r\n" : text.Contains('\n') ? "\n" : "\r\n";
        var lines = text.Replace("\r\n", "\n").Split('\n').ToList();
        if (lines.Count > 0 && lines[^1].Length == 0) lines.RemoveAt(lines.Count - 1); // trailing newline
        return new IniFile(lines, newline);
    }

    private static (string key, string value, string comment)? Split(string line)
    {
        var body = line;
        var comment = "";
        var hash = line.IndexOf('#');
        if (hash >= 0)
        {
            body = line[..hash];
            comment = line[hash..];
        }
        var eq = body.IndexOf('=');
        if (eq < 0) return null;
        var key = body[..eq].Trim();
        if (key.Length == 0) return null;
        return (key, body[(eq + 1)..].Trim(), comment);
    }

    public string? Get(string key)
    {
        string? found = null;
        foreach (var line in _lines)
        {
            var kv = Split(line);
            if (kv != null && kv.Value.key == key) found = kv.Value.value;
        }
        return string.IsNullOrEmpty(found) ? null : found;
    }

    /// <summary>Sets every occurrence of the key (keeping an inline comment); appends if missing.</summary>
    public void Set(string key, string value)
    {
        var any = false;
        for (var i = 0; i < _lines.Count; i++)
        {
            var kv = Split(_lines[i]);
            if (kv == null || kv.Value.key != key) continue;
            any = true;
            _lines[i] = kv.Value.comment.Length > 0 ? $"{key}={value} {kv.Value.comment}" : $"{key}={value}";
        }
        if (!any) _lines.Add($"{key}={value}");
    }

    public string ToText() => _lines.Count == 0 ? "" : string.Join(_newline, _lines) + _newline;

    public void Save(string path)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        File.WriteAllText(path, ToText(), new UTF8Encoding(false));
    }

    public static bool ParseBool(string? v, bool def) =>
        v == null ? def : !(v == "0" || v == "false" || v == "off" || v == "no");

    public static long ParseInt(string? v, long def)
    {
        if (v == null) return def;
        var i = 0;
        if (i < v.Length && (v[i] == '-' || v[i] == '+')) i++;
        var start = i;
        while (i < v.Length && char.IsAsciiDigit(v[i])) i++;
        return i > start && long.TryParse(v[..i], out var n) ? n : def;
    }
}

/// <summary>The keys documented in SPEC.md.</summary>
internal static class IniKeys
{
    public const string DiskCache = "disk_cache";
    public const string GuestAstc = "guest_astc";
    public const string AstcDecoder = "astc_decoder";
    public const string AstcThreads = "astc_threads";
    public const string TextureCache = "texture_cache";
    public const string TextureCacheMaxMb = "texture_cache_max_mb";
    public const string TextureCacheMinPixels = "texture_cache_min_pixels";

    public static readonly (string key, string env)[] EnvOverrides =
    {
        (DiskCache, "ANGLE_WSA_DISK_CACHE"),
        (GuestAstc, "ANGLE_WSA_GUEST_ASTC"),
        (AstcDecoder, "ANGLE_WSA_ASTC_DECODER"),
        (AstcThreads, "ANGLE_WSA_ASTC_THREADS"),
        (TextureCache, "ANGLE_WSA_TEXTURE_CACHE"),
        (TextureCacheMaxMb, "ANGLE_WSA_TEXTURE_CACHE_MAX_MB"),
        (TextureCacheMinPixels, "ANGLE_WSA_TEXTURE_CACHE_MIN_PIXELS"),
    };
}
