namespace Sts2TasMod;

/// Treasure room choices, Godot-free so they are unit-tested in bridge/Sts2TasMod.Tests. Unopened chest: open it.
/// Opened: one choice per relic that has a model (holders exist before the chest opens but have none; reading it threw
/// on every frame, live: 1245 failed snapshots), then nothing but leave_room. leave_room is offered only once there
/// is nothing left to take (round 35: the policy left an unopened chest, 'treasure proceed' with no relic).
internal static class TreasurePlan
{
    internal static List<(string Kind, string Id)> Choices(bool chestOpened, IEnumerable<string?> relicIds)
    {
        return chestOpened
            ? relicIds.OfType<string>().Select(id => ("relic", id)).ToList()
            : [("chest", "CHEST")];
    }

    /// relicsPending: the chest is open but its holders have no model yet (spawn animation); leaving then skips them.
    internal static bool OffersLeave(IReadOnlyCollection<(string Kind, string Id)> choices, bool relicsPending) =>
        choices.Count == 0 && !relicsPending;

    internal enum Move { OpenChest, Wait, TakeRelic, Proceed }

    /// What a command does in the treasure room, whatever the policy chose. Proceeding before the chest is open opens the
    /// map with travel disabled (NTreasureRoom enables travel only in OpenChest or on skip), which left the run stuck on
    /// a map with no travelable node for 30 min (round 47: 'leave_room' -> 'treasure proceed' with no 'open chest').
    /// So an unopened chest is always opened, and nothing happens while its relics are still spawning.
    internal static Move Step(bool chestOpened, bool relicsPending, int? slot, int relicCount) =>
        !chestOpened ? Move.OpenChest
        : relicsPending ? Move.Wait
        : slot is int index && index >= 0 && index < relicCount ? Move.TakeRelic
        : Move.Proceed;
}
