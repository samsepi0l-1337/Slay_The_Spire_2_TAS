using Godot;
using MegaCrit.Sts2.Core.Nodes.Screens.CharacterSelect;
using MegaCrit.Sts2.Core.Runs;

namespace Sts2TasMod;

// The agent sends {"character": "SILENT"} over the pipe; the next character-select screen picks that button.
internal static class CharacterPick
{
    private static readonly string[] Known = ["IRONCLAD", "SILENT", "DEFECT", "REGENT", "NECROBINDER"];
    private static volatile string _target = "IRONCLAD";

    internal static string Target => _target;

    internal static void SetTarget(string? name)
    {
        var upper = (name ?? "").Trim().ToUpperInvariant();
        if (Array.IndexOf(Known, upper) < 0)
        {
            GD.PrintErr($"Sts2TasMod unknown character '{name}', keeping {_target}");
            return;
        }
        _target = upper;
        GD.Print($"Sts2TasMod character target {_target}");
    }

    internal static string? Current()
    {
        try
        {
            var run = RunManager.Instance?.DebugOnlyGetState();
            return run?.Players.Count > 0 ? run.Players[0].Character.Id.Entry : null;
        }
        catch (Exception)
        {
            return null;
        }
    }

    // Select() fires the delegate exactly like focusing the button; locked targets fall back to IRONCLAD.
    internal static bool SelectTarget(Node screen)
    {
        var buttons = Nodes.FindAll(screen, "NCharacterSelectButton").OfType<NCharacterSelectButton>().ToList();
        var pick = Find(buttons, _target) ?? Find(buttons, "IRONCLAD");
        if (pick is null)
        {
            return false;
        }
        pick.Select();
        // Learn from Ascension 0: the panel otherwise restores the profile's preferred level (seen: A10 IRONCLAD).
        foreach (var panel in Nodes.FindAll(screen, "NAscensionPanel").OfType<NAscensionPanel>())
        {
            panel.SetAscensionLevel(0);
        }
        GD.Print($"Sts2TasMod character {pick.Character.Id.Entry} (target {_target}) ascension 0");
        return true;
    }

    private static NCharacterSelectButton? Find(List<NCharacterSelectButton> buttons, string name)
    {
        return buttons.FirstOrDefault(button => !button.IsRandom && !button.IsLocked && button.Character?.Id.Entry == name);
    }
}
