using Sts2TasMod;
using Xunit;

public class RewardSyncTests
{
    // Same private layout as RewardsSetSynchronizer / PlayerRewardState in sts2.dll v0.111.1.
    private sealed class PlayerState
    {
        public List<object> rewardsStack = [];
    }

    private sealed class Synchronizer
    {
        private readonly List<PlayerState> _rewardStates;
        public Synchronizer(params PlayerState[] states) => _rewardStates = [.. states];
    }

    [Fact]
    public void EmptyStackMeansTheVisibleScreenIsStale()
    {
        Assert.False(RewardSync.AnyOpen(new Synchronizer(new PlayerState())));
        Assert.False(RewardSync.AnyOpen(new Synchronizer()));
    }

    [Fact]
    public void OfferedSetIsOpen()
    {
        var player = new PlayerState();
        player.rewardsStack.Add(new object());
        Assert.True(RewardSync.AnyOpen(new Synchronizer(new PlayerState(), player)));
    }

    [Fact]
    public void UnknownLayoutNeverHidesRewards()
    {
        Assert.True(RewardSync.AnyOpen(null));
        Assert.True(RewardSync.AnyOpen(new object()));
    }
}
