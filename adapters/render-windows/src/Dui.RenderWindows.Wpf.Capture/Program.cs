using System.Globalization;
using System.IO;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Dui.RenderWindows.Core;
using Dui.RenderWindows.Wpf;

namespace Dui.RenderWindows.Wpf.Capture;

public static class Program
{
    [STAThread]
    public static async Task<int> Main(string[] args)
    {
        if (args.Length < 2)
        {
            Console.Error.WriteLine("usage: Dui.RenderWindows.Wpf.Capture MODEL.json OUT.png [width] [height] [fontScale] [screen-or-component]");
            return 2;
        }

        double width = Number(args, 2, 390);
        double height = Number(args, 3, 844);
        double fontScale = Number(args, 4, 1);
        string? screen = args.Length > 5 ? args[5] : null;
        RenderEnvironment environment = new()
        {
            Width = width,
            Height = height,
            FontScale = fontScale,
        };
        DuiModel model = DuiModel.Parse(await File.ReadAllTextAsync(args[0]));
        RenderPlan plan = LayoutEngine.Create(model, environment, new WpfTextMeasurer(), screen);
        FrameworkElement visual = WpfRenderer.Render(plan);
        visual.Measure(new Size(width, height));
        visual.Arrange(new Rect(0, 0, width, height));
        visual.UpdateLayout();

        int pixelWidth = Math.Max(1, (int)Math.Round(width * environment.ScaleFactor));
        int pixelHeight = Math.Max(1, (int)Math.Round(height * environment.ScaleFactor));
        RenderTargetBitmap bitmap = new(
            pixelWidth,
            pixelHeight,
            96 * environment.ScaleFactor,
            96 * environment.ScaleFactor,
            PixelFormats.Pbgra32);
        bitmap.Render(visual);
        PngBitmapEncoder encoder = new();
        encoder.Frames.Add(BitmapFrame.Create(bitmap));
        await using (FileStream output = File.Create(args[1]))
        {
            encoder.Save(output);
        }

        Console.WriteLine($"captured {args[1]} {pixelWidth}x{pixelHeight}; diagnostics={plan.Diagnostics.Count}");
        return 0;
    }

    private static double Number(string[] args, int index, double fallback) =>
        args.Length > index && double.TryParse(args[index], NumberStyles.Float, CultureInfo.InvariantCulture, out double value)
            ? value
            : fallback;
}
