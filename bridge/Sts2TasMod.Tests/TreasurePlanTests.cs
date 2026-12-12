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
}
