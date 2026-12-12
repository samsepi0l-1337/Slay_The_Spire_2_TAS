using Sts2TasMod;
using Xunit;

public class ProceededScreensTests
{
    private sealed record Screen(ulong Id, bool Shown);

    private static Screen? Live(ProceededScreens set, params Screen[] screens) =>
        set.FirstLive(screens, s => s.Shown, s => s.Id);

    [Fact]
    public void ProceededScreenStaysClosedWithoutATimeLimit()
    {
        var set = new ProceededScreens();
        var old = new Screen(1, true);
        Assert.Same(old, Live(set, old));
        set.Add(1);
        Assert.Null(Live(set, old));
        Assert.Null(Live(set, new Screen(2, false), old));
    }

    [Fact]
    public void NewRewardsScreenIsLiveWhileTheOldOneCloses()
    {
        var set = new ProceededScreens();
        set.Add(1);
        var fresh = new Screen(2, true);
        Assert.Same(fresh, Live(set, new Screen(1, true), fresh));
    }
}
