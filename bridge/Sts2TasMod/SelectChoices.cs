using Godot;
using MegaCrit.Sts2.Core.Nodes.Cards;
using MegaCrit.Sts2.Core.Nodes.Cards.Holders;
using MegaCrit.Sts2.Core.Nodes.Relics;
using MegaCrit.Sts2.Core.Nodes.Screens;
using MegaCrit.Sts2.Core.Nodes.Screens.CardSelection;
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
    /// Rewards screens we proceeded from. The game instantiates a new NRewardsScreen per rewards set and frees the old
    /// one in AfterOverlayClosed, so a proceeded instance never becomes live again (live: a 10 s window expired during a
    /// slow map travel and the closing screen's button raised "not currently viewing any reward set").
    private static readonly HashSet<ulong> ProceededRewards = [];

    internal static List<Dictionary<string, object?>> Capture(bool awaitingConfirm)
    {
        if (awaitingConfirm)
        {
            return [Choice("confirm", "CONFIRM")];
        }
        if (Picks() is { } picks)
        {
            var list = picks.Select(p => Choice(p.Kind, p.Id)).ToList();
            if (list.Count == 0 || CanSkip())
            {
                list.Add(Choice(list.Count == 0 ? "confirm" : "skip", list.Count == 0 ? "CONFIRM" : "SKIP"));
            }
            return list;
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
            if (ConfirmReady() is not null)
            {
                cards.Add(Choice("confirm", "CONFIRM"));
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
        if (Picks() is { } picks)
        {
            return ApplyPick(picks, slot);
        }
        var holders = Holders();
        if (holders.Count > 0)
        {
            if (slot >= 0 && slot < holders.Count)
            {
                holders[slot].EmitSignal(NCardHolder.SignalName.Pressed, holders[slot]);
                GD.Print($"Sts2TasMod select card {slot} {holders[slot].CardModel!.Id.Entry}");
                return holders[slot].CardModel!.Id.Entry;
            }
            var skipSlot = CanSkip() ? holders.Count : -1;
            if (slot != skipSlot && ConfirmReady() is Node confirm && (Nodes.ClickControl(confirm) || Nodes.ForceClickRaw(confirm)))
            {
                GD.Print("Sts2TasMod select confirm");
                return "SKIP";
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

    /// Neow packs (NChooseABundleSelectionScreen) and relic picks (NChooseARelicSelection), as in MegaCrit AutoSlay
    /// ChooseABundleScreenHandler / ChooseARelicScreenHandler. Null when neither screen is on top; an empty list while a
    /// chosen pack waits for its confirm button.
    private static List<(Node Click, string Kind, string Id)>? Picks()
    {
        return TopOverlay() switch
        {
            NChooseABundleSelectionScreen bundles => Nodes.FindAll(bundles, "NCardBundle").OfType<NCardBundle>()
                .Where(b => Nodes.IsShown(b.Hitbox))
                .Select(b => ((Node)b.Hitbox, "bundle", string.Join("+", b.Bundle.Select(c => c.Id.Entry)))).ToList(),
            NChooseARelicSelection relics => Nodes.FindAll(relics, "NRelicBasicHolder").OfType<NRelicBasicHolder>()
                .Where(Nodes.IsShown).Select(h => ((Node)h, "relic", h.Relic.Model.Id.Entry)).ToList(),
            _ => null
        };
    }

    private static string? ApplyPick(List<(Node Click, string Kind, string Id)> picks, int slot)
    {
        if (slot >= 0 && slot < picks.Count)
        {
            _ = Nodes.ClickControl(picks[slot].Click) || Nodes.ForceClickRaw(picks[slot].Click);
            GD.Print($"Sts2TasMod pick {picks[slot].Kind} {slot} {picks[slot].Id}");
        }
        else if (picks.Count > 0)
        {
            return Skip() ? "SKIP" : null;
        }
        // A chosen pack opens a preview; confirm it right away (no-op for relics, which close on click).
        if (TopOverlay() is NChooseABundleSelectionScreen screen && screen.GetNodeOrNull("%Confirm") is Node confirm
            && (Nodes.ClickControl(confirm) || Nodes.ForceClickRaw(confirm)))
        {
            GD.Print("Sts2TasMod pick confirm");
        }
        return "SKIP";
    }

    /// Multi-select grids that need a manual confirm (NCombatPileCardSelectScreen: pressing a card toggles it, the
    /// selection completes only on %Confirm). Live log: 'select card 0 STRIKE_DEFECT' repeated for 10 minutes.
    private static Node? ConfirmReady()
    {
        return TopOverlay()?.GetNodeOrNull("%Confirm") is Node confirm && Nodes.IsShown(confirm) && Nodes.Enabled(confirm)
            ? confirm
            : null;
    }

    private static Node? TopOverlay()
    {
        try
        {
            return NOverlayStack.Instance?.Peek() as Node;
        }
        catch (Exception)
        {
            return null;
        }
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
        return Nodes.FindAll(Nodes.Root(), "NRewardsScreen")
            .FirstOrDefault(rewards => Nodes.IsShown(rewards) && !ProceededRewards.Contains(rewards.GetInstanceId()));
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
            ProceededRewards.Add(screen.GetInstanceId());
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
