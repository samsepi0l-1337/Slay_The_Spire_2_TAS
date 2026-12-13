using Sts2TasMod;
using Xunit;

public class TreasurePlanTests
{
    [Fact]
    public void UnopenedChestIsOpenedEvenWithModelLessHolders()
    {
        Assert.Equal([("chest", "CHEST")], TreasurePlan.Choices(false, [null, null]));
    }

    [Fact]
    public void OpenedChestOffersRelicsWithAModel()
    {
        Assert.Equal([("relic", "ANCHOR")], TreasurePlan.Choices(true, [null, "ANCHOR"]));
    }

    [Fact]
    public void TakenRelicLeavesOnlyLeaveRoom()
    {
        Assert.Empty(TreasurePlan.Choices(true, []));
    }

    [Fact]
    public void LeaveOnlyWhenNothingIsLeftToTake()
    {
        Assert.False(TreasurePlan.OffersLeave(TreasurePlan.Choices(false, []), false));
        Assert.False(TreasurePlan.OffersLeave(TreasurePlan.Choices(true, ["ANCHOR"]), false));
        Assert.False(TreasurePlan.OffersLeave(TreasurePlan.Choices(true, [null]), true));
        Assert.True(TreasurePlan.OffersLeave(TreasurePlan.Choices(true, []), false));
    }
}
