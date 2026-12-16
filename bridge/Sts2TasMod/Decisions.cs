namespace Sts2TasMod;

internal static class Decisions
{
    internal static Dictionary<string, object?> Act(string type, params (string Key, int Value)[] args) =>
        new() { ["action_type"] = type, ["args"] = args.ToDictionary(arg => arg.Key, arg => arg.Value) };

    internal static List<Dictionary<string, object?>> Rest(bool proceed, IEnumerable<bool> enabled)
    {
        List<Dictionary<string, object?>> actions = [];
        if (!proceed)
        {
            int slot = 0;
            foreach (var available in enabled)
            {
                if (available) actions.Add(Act("choose_rest_option", ("choice_slot", slot)));
                slot++;
            }
        }
        if (actions.Count == 0) actions.Add(Act("leave_room"));
        return actions;
    }

    internal static bool CanBuy(bool stocked, bool affordable, bool potion, bool freeSlot) =>
        stocked && affordable && (!potion || freeSlot);
}

// The synchronizer can take several frames to set IsQueued. Two copies of a potion have distinct locks.
internal sealed class PotionLock
{
    private const long DurationMs = 3000;
    private readonly Dictionary<object, long> _used = new(ReferenceEqualityComparer.Instance);

    internal bool Contains(object potion, long now) =>
        _used.TryGetValue(potion, out var at) && now - at < DurationMs;

    internal void Mark(object potion, long now)
    {
        foreach (var (key, at) in _used)
            if (now - at >= DurationMs) _used.Remove(key);
        _used[potion] = now;
    }
}
