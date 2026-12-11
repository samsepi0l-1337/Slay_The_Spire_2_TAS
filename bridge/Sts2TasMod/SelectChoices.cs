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
    private static ulong? _closedRewards;
    private static long _closedAtMs;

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

    /// The shown rewards screen, unless it is the one we already proceeded from and it is still animating out.
    /// Clicking a button on that closing screen raises "not currently viewing any reward set".
    internal static Node? LiveRewardsScreen()
    {
        if (Nodes.FindType(Nodes.Root(), "NRewardsScreen") is not Node rewards || !Nodes.IsShown(rewards))
        {
            _closedRewards = null;
            return null;
        }
        if (_closedRewards == rewards.GetInstanceId() && System.Environment.TickCount64 - _closedAtMs < 10000)
        {
            return null;
        }
        _closedRewards = null;
        return rewards;
    }

    /// False for reward buttons that belong to a rewards screen we already proceeded from.
    internal static bool OnLiveRewards(Node button)
    {
        for (var node = button.GetParent(); node is not null; node = node.GetParent())
        {
            if (node.GetType().Name == "NRewardsScreen")
            {
                return ReferenceEquals(node, LiveRewardsScreen());
            }
        }
        return true;
    }

    internal static void MarkProceeded(Node? screen)
    {
        if (screen is not null)
        {
            _closedRewards = screen.GetInstanceId();
            _closedAtMs = System.Environment.TickCount64;
        }
    }

    private static List<NRewardButton> RewardButtons()
    {
        return Nodes.FindAll(Nodes.Root(), "NRewardButton").OfType<NRewardButton>()
            .Where(b => Nodes.IsShown(b) && b.IsEnabled && !OverlayClicks.IsClaimed(b) && OnLiveRewards(b)).ToList();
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
