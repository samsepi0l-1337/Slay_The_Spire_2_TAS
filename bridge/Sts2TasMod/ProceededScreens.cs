namespace Sts2TasMod;

/// Overlay screens the bridge already proceeded from, by instance id. The game instantiates a new NRewardsScreen per
/// rewards set and frees the old one in AfterOverlayClosed, so a proceeded instance must never become live again (live: a
/// 10 s window expired during a slow map travel and the closing screen's button raised "not currently viewing any reward
/// set"). Godot-free so it is unit-tested in bridge/Sts2TasMod.Tests.
internal sealed class ProceededScreens
{
    private readonly HashSet<ulong> _ids = [];

    public void Add(ulong id) => _ids.Add(id);

    /// The first shown screen that was not proceeded from, or null.
    public T? FirstLive<T>(IEnumerable<T> screens, Func<T, bool> shown, Func<T, ulong> id) where T : class =>
        screens.FirstOrDefault(screen => shown(screen) && !_ids.Contains(id(screen)));
}
