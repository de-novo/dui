using System.Globalization;
using System.Windows;
using System.Windows.Media;
using Dui.RenderWindows.Core;

namespace Dui.RenderWindows.Wpf;

internal static class WpfValues
{
    public static Color Color(ColorValue color)
    {
        string hex = color.Value.TrimStart('#');
        byte red = byte.Parse(hex[..2], NumberStyles.HexNumber, CultureInfo.InvariantCulture);
        byte green = byte.Parse(hex[2..4], NumberStyles.HexNumber, CultureInfo.InvariantCulture);
        byte blue = byte.Parse(hex[4..6], NumberStyles.HexNumber, CultureInfo.InvariantCulture);
        byte alpha = hex.Length == 8
            ? byte.Parse(hex[6..8], NumberStyles.HexNumber, CultureInfo.InvariantCulture)
            : (byte)255;
        return System.Windows.Media.Color.FromArgb(alpha, red, green, blue);
    }

    public static Brush? Brush(EffectiveStyle style, string property) =>
        style.Color(property) is ColorValue color ? new SolidColorBrush(Color(color)) : null;

    public static FontFamily FontFamily(string familyList)
    {
        string first = familyList.Split(',')[0].Trim().Trim('"', '\'');
        if (first.Length == 0 || first is "sans-serif" or "serif" or "system-ui")
        {
            first = "Segoe UI";
        }

        return new FontFamily(first);
    }

    public static FontWeight FontWeight(double weight) =>
        weight switch
        {
            <= 100 => FontWeights.Thin,
            <= 200 => FontWeights.ExtraLight,
            <= 300 => FontWeights.Light,
            <= 400 => FontWeights.Normal,
            <= 500 => FontWeights.Medium,
            <= 600 => FontWeights.SemiBold,
            <= 700 => FontWeights.Bold,
            <= 800 => FontWeights.ExtraBold,
            _ => FontWeights.Black,
        };

    public static Transform? Transform(EffectiveStyle style, RenderEnvironment environment, double width, double height)
    {
        if (style.FinalValue("transform") is not TransformsValue transforms)
        {
            return null;
        }

        TransformGroup group = new();
        foreach (TransformOperation operation in transforms.Operations)
        {
            switch (operation)
            {
                case Dui.RenderWindows.Core.TranslateTransform translate:
                    group.Children.Add(new System.Windows.Media.TranslateTransform(
                        LengthResolver.Resolve(translate.X, Context(style, environment, width)),
                        LengthResolver.Resolve(translate.Y, Context(style, environment, height))));
                    break;
                case Dui.RenderWindows.Core.ScaleTransform scale:
                    group.Children.Add(new System.Windows.Media.ScaleTransform(scale.X, scale.Y));
                    break;
                case Dui.RenderWindows.Core.RotateTransform rotate:
                    group.Children.Add(new System.Windows.Media.RotateTransform(rotate.Degrees));
                    break;
            }
        }

        return group;
    }

    public static Point TransformOrigin(EffectiveStyle style, RenderEnvironment environment)
    {
        double x = Origin(style, environment, "transformOriginX");
        double y = Origin(style, environment, "transformOriginY");
        return new Point(x, y);
    }

    private static double Origin(EffectiveStyle style, RenderEnvironment environment, string property)
    {
        StyleValue? value = style.FinalValue(property);
        if (value is null)
        {
            return 0.5;
        }

        if (value is LengthValue length && length.Length.Unit == "percent")
        {
            return length.Length.Value / 100;
        }

        return 0.5;
    }

    public static LengthContext Context(EffectiveStyle style, RenderEnvironment environment, double basis) =>
        StyleResolver.LengthContextFor(environment, style, basis);
}
