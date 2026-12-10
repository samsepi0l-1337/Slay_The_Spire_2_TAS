using Godot;
using MegaCrit.Sts2.Core.Nodes.Cards.Holders;
using MegaCrit.Sts2.Core.Nodes.Rewards;
using MegaCrit.Sts2.Core.Nodes.Screens.Overlays;
using MegaCrit.Sts2.Core.Rewards;

namespace Sts2TasMod;

/// Learnable reward / deck-selection choices. Card reward rows, card removal (shop), upgrade (rest SMITH),
/// transform and other deck grids expose one choice per visible card plus skip when the screen allows it.
/// The rewards list exposes one choice per unclaimed NRewardButton plus proceed (skip the rest),
/// mirroring MegaCrit AutoSlay RewardsScreenHandler.
internal static class SelectChoices
{
    private static readonly string[] SkipButtons = ["NCardRewardAlternativeButton", "NChoiceSelectionSkipButton", "NSkipButton"];

    internal static List<Dictionary<string, object?>> Capture(bool awaitingConfirm)
    {
        if (awaitingConfirm)
        {
            return [Choice("confirm", "CONFIRM")];
        }
        var holders = Holders();
        if (holders.Count > 0)
        {
            var cards = holders.Select(h => new Dictionary<string, object?>
            {
                ["kind"] = "card", ["id"] = h.CardModel!.Id.Entry, ["upgraded"] = h.CardModel.IsUpgraded
            }).ToList();
            if (CanSkip())
            {
                cards.Add(Choice("skip", "SKIP"));
            }
            return cards;
        }
        var buttons = RewardButtons();
        var rewards = buttons.Select(b => Choice(RewardKind(b), RewardKind(b).ToUpperInvariant())).ToList();
        rewards.Add(Choice("proceed", "PROCEED"));
        return rewards;
    }

    /// Returns null when the slot does not address a learnable choice so the legacy claim flow runs.
    internal static string? Apply(int slot)
    {
        var holders = Holders();
        if (holders.Count > 0)
        {
            if (slot >= 0 && slot < holders.Count)
            {
                holders[slot].EmitSignal(NCardHolder.SignalName.Pressed, holders[slot]);
                GD.Print($"Sts2TasMod select card {slot} {holders[slot].CardModel!.Id.Entry}");
                return holders[slot].CardModel!.Id.Entry;
            }
            return Skip() ? "SKIP" : null;
        }
        var buttons = RewardButtons();
        if (slot >= 0 && slot < buttons.Count && Nodes.ClickControl(buttons[slot]))
        {
            OverlayClicks.MarkClaimed(buttons[slot]);
            GD.Print($"Sts2TasMod claim reward {slot} {RewardKind(buttons[slot])}");
            return "REWARD";
        }
        if (slot == buttons.Count && OverlayClicks.ProceedRewards())
        {
            GD.Print("Sts2TasMod rewards proceed (skip rest)");
            return "SKIP";
        }
        return null;
    }

    internal static List<NCardHolder> Holders()
    {
        var scope = Scope();
        if (scope is null)
        {
            return [];
        }
        return Nodes.FindAll(scope, "NCardHolder").Concat(Nodes.FindAll(scope, "NGridCardHolder"))
            .OfType<NCardHolder>().Where(h => h.CardModel is not null && Nodes.IsShown(h)).Distinct().ToList();
    }

    private static Node? Scope()
    {
        var root = Nodes.Root();
        if (Nodes.FindType(root, "NCardRewardSelectionScreen") is Node reward && Nodes.IsShown(reward))
        {
            return reward;
        }
        try
        {
            if (NOverlayStack.Instance?.Peek() is Node top && top.GetType().Name.Contains("Select", StringComparison.Ordinal))
            {
                return top;
            }
        }
        catch (Exception)
        {
        }
        return null;
    }

    private static List<NRewardButton> RewardButtons()
    {
        return Nodes.FindAll(Nodes.Root(), "NRewardButton").OfType<NRewardButton>()
            .Where(b => Nodes.IsShown(b) && b.IsEnabled && !OverlayClicks.IsClaimed(b)).ToList();
    }

    private static string RewardKind(NRewardButton button)
    {
        return button.Reward switch
        {
            PotionReward => "potion",
            GoldReward => "gold",
            CardReward => "card_reward",
            RelicReward => "relic",
            _ => (button.Reward?.GetType().Name ?? "reward").ToLowerInvariant()
        };
    }

    private static bool CanSkip()
    {
        if (SkipButtons.Any(name => Nodes.FindAll(Nodes.Root(), name).Any(Nodes.IsShown)))
        {
            return true;
        }
        try
        {
            return NOverlayStack.Instance?.Peek() is Node top && top.GetNodeOrNull("%Close") is Node close && Nodes.IsShown(close);
        }
        catch (Exception)
        {
            return false;
        }
    }

    private static bool Skip()
    {
        var reward = Nodes.FindType(Nodes.Root(), "NCardRewardSelectionScreen");
        return reward is not null && Nodes.IsShown(reward) ? OverlayClicks.SkipRewardCards(reward) : OverlayClicks.ClickSkip();
    }

    private static Dictionary<string, object?> Choice(string kind, string id)
    {
        return new Dictionary<string, object?> { ["kind"] = kind, ["id"] = id };
    }
}
