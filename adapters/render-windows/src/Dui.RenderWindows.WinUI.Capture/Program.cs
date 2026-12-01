using System.Globalization;
using Dui.RenderWindows.Core;
using Dui.RenderWindows.WinUI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Graphics.Imaging;
using Windows.Storage.Streams;

namespace Dui.RenderWindows.WinUI.Capture;

public static class Program
{
    private static string[] captureArgs = [];

    [STAThread]
    public static void Main(string[] args)
    {
        captureArgs = args;
        Application.Start(_ => new CaptureApplication());
    }

    private sealed class CaptureApplication : Application
    {
        protected override async void OnLaunched(LaunchActivatedEventArgs arguments)
        {
            int exitCode = await RunCapture();
            Environment.Exit(exitCode);
        }

        private static async Task<int> RunCapture()
        {
            if (captureArgs.Length < 2)
            {
                Console.Error.WriteLine("usage: Dui.RenderWindows.WinUI.Capture MODEL.json OUT.png [width] [height] [fontScale] [screen-or-component]");
                return 2;
            }

            double width = Number(captureArgs, 2, 390);
            double height = Number(captureArgs, 3, 844);
            double fontScale = Number(captureArgs, 4, 1);
            string? screen = captureArgs.Length > 5 ? captureArgs[5] : null;
            RenderEnvironment environment = new()
            {
                Width = width,
                Height = height,
                FontScale = fontScale,
            };
            DuiModel model = DuiModel.Parse(await File.ReadAllTextAsync(captureArgs[0]));
            RenderPlan plan = LayoutEngine.Create(model, environment, new WinUITextMeasurer(), screen);
            FrameworkElement visual = WinUIRenderer.Render(plan);
            Window window = new()
            {
                Content = visual,
            };
            window.Activate();
            visual.Measure(new Windows.Foundation.Size(width, height));
            visual.Arrange(new Windows.Foundation.Rect(0, 0, width, height));
            visual.UpdateLayout();
            await Task.Delay(250);

            int pixelWidth = Math.Max(1, (int)Math.Round(width * environment.ScaleFactor));
            int pixelHeight = Math.Max(1, (int)Math.Round(height * environment.ScaleFactor));
            RenderTargetBitmap bitmap = new();
            await bitmap.RenderAsync(visual, pixelWidth, pixelHeight);
            IBuffer pixels = await bitmap.GetPixelsAsync();
            byte[] raw = new byte[pixels.Length];
            using (DataReader reader = DataReader.FromBuffer(pixels))
            {
                reader.ReadBytes(raw);
            }

            using InMemoryRandomAccessStream encoded = new();
            BitmapEncoder encoder = await BitmapEncoder.CreateAsync(BitmapEncoder.PngEncoderId, encoded);
            encoder.SetPixelData(
                BitmapPixelFormat.Bgra8,
                BitmapAlphaMode.Premultiplied,
                (uint)pixelWidth,
                (uint)pixelHeight,
                96 * environment.ScaleFactor,
                96 * environment.ScaleFactor,
                raw);
            await encoder.FlushAsync();
            byte[] png = new byte[encoded.Size];
            using DataReader output = new(encoded.GetInputStreamAt(0));
            await output.LoadAsync((uint)encoded.Size);
            output.ReadBytes(png);
            await File.WriteAllBytesAsync(captureArgs[1], png);
            Console.WriteLine($"captured {captureArgs[1]} {pixelWidth}x{pixelHeight}; diagnostics={plan.Diagnostics.Count}");
            return 0;
        }

        private static double Number(string[] args, int index, double fallback) =>
            args.Length > index && double.TryParse(args[index], NumberStyles.Float, CultureInfo.InvariantCulture, out double value)
                ? value
                : fallback;
    }
}
