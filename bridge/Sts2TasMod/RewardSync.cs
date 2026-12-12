using System.Collections;
using System.Reflection;

namespace Sts2TasMod;

/// Whether the game is offering a rewards set to the player right now. NRewardButton.GetReward throws "not currently
/// viewing any reward set" when RewardsSetSynchronizer's local rewards stack is empty (live: a map node chosen right after
/// a combat win left the room, then the rewards screen that appeared was clicked). RewardsSet.Offer pushes the set
/// (BeginRewardsSet) before NRewardsScreen.ShowScreen, so an empty stack means no reward button may be clicked (the
/// screen can still need its proceed button once every reward was taken).
/// Reads private fields by name, so it is game-type free and unit-tested in bridge/Sts2TasMod.Tests.
internal static class RewardSync
{
    private const BindingFlags Fields = BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic;

    /// True when any player's rewards stack is non-empty (single player: the local one). Unknown layout counts as
    /// open so a game update cannot hide every reward.
    internal static bool AnyOpen(object? synchronizer)
    {
        if (synchronizer?.GetType().GetField("_rewardStates", Fields)?.GetValue(synchronizer) is not IEnumerable states)
        {
            return true;
        }
        foreach (var state in states)
        {
            var stack = state?.GetType().GetField("rewardsStack", Fields)?.GetValue(state);
            if (stack is not ICollection collection || collection.Count > 0)
            {
                return true;
            }
        }
        return false;
    }
}

/// Rewards screen choices, Godot-free so they are unit-tested: one per unclaimed reward while the game offers the set,
/// and always "proceed" (after the last reward the set closes but the screen still waits for its proceed button).
internal static class RewardPlan
{
    internal static List<(string Kind, string Id)> Choices(bool offered, IEnumerable<string> unclaimed)
    {
        var choices = offered ? unclaimed.Select(kind => (kind, kind.ToUpperInvariant())).ToList() : [];
        choices.Add(("proceed", "PROCEED"));
        return choices;
    }
}
