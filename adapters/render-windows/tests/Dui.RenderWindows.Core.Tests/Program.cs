using Dui.RenderWindows.Core;

if (args.Length == 0)
{
    Console.Error.WriteLine("usage: Dui.RenderWindows.Core.Tests MODEL.json...");
    return 2;
}

int checkedModels = 0;
foreach (string path in args)
{
    DuiModel model = DuiModel.Parse(await File.ReadAllTextAsync(path));
    RenderPlan desktop = LayoutEngine.Create(
        model,
        new RenderEnvironment { Width = 1440, Height = 920, FontScale = 1 },
        EstimatedTextMeasurer.Instance);
    RenderPlan mobile = LayoutEngine.Create(
        model,
        new RenderEnvironment { Width = 390, Height = 844, FontScale = 1.25 },
        EstimatedTextMeasurer.Instance);
    if (desktop.Root.Frame.Width < 0 || mobile.Root.Frame.Width < 0)
    {
        throw new InvalidOperationException($"{path}: negative frame");
    }

    if (desktop.Root.Id != model.SelectComponent().Root.Id)
    {
        throw new InvalidOperationException($"{path}: root id mismatch");
    }

    if (model.Motion.Count > 0 && desktop.Motion.Count != model.Motion.Count)
    {
        throw new InvalidOperationException($"{path}: motion projection mismatch");
    }

    checkedModels += 1;
    Console.WriteLine($"planned {path}: desktop={desktop.Root.Frame.Width:0.##} mobile={mobile.Root.Frame.Width:0.##} motion={desktop.Motion.Count}");
}

Console.WriteLine($"{checkedModels} model(s) planned");
return 0;
