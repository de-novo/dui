using System.Text.Json;

namespace Dui.RenderWindows.Core;

internal static class JsonUtilities
{
    public static bool TryGet(this JsonElement element, string name, out JsonElement value)
    {
        if (element.ValueKind == JsonValueKind.Object && element.TryGetProperty(name, out value))
        {
            return true;
        }

        value = default;
        return false;
    }

    public static string RequiredString(this JsonElement element, string name)
    {
        if (!element.TryGet(name, out JsonElement value) || value.ValueKind != JsonValueKind.String)
        {
            throw new FormatException($"expected string property '{name}'");
        }

        return value.GetString() ?? throw new FormatException($"string property '{name}' is null");
    }

    public static string? OptionalString(this JsonElement element, string name) =>
        element.TryGet(name, out JsonElement value) && value.ValueKind == JsonValueKind.String
            ? value.GetString()
            : null;

    public static double RequiredNumber(this JsonElement element, string name)
    {
        if (!element.TryGet(name, out JsonElement value) || !value.TryGetDouble(out double number))
        {
            throw new FormatException($"expected numeric property '{name}'");
        }

        return number;
    }

    public static JsonElement CloneElement(this JsonElement element) => element.Clone();
}
