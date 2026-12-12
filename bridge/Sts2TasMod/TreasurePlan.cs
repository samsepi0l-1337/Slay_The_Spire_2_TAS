namespace Sts2TasMod;

/// Treasure room choices, Godot-free so they are unit-tested in bridge/Sts2TasMod.Tests. Unopened chest: open it.
/// Opened: one choice per relic that has a model (holders exist before the chest opens but have none; reading it threw
/// on every frame, live: 1245 failed snapshots), then nothing but leave_room.
internal static class TreasurePlan
{
    internal static List<(string Kind, string Id)> Choices(bool chestOpened, IEnumerable<string?> relicIds)
    {
        return chestOpened
            ? relicIds.OfType<string>().Select(id => ("relic", id)).ToList()
            : [("chest", "CHEST")];
    }
}
