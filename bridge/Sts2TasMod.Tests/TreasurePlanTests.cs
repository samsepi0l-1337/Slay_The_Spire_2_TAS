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

    [Fact]
    public void UnopenedChestIsOpenedWhateverWasChosen()
    {
        // Round 47: leave_room (slot null) in an unopened treasure room proceeded and stranded the run on the map.
        foreach (int? slot in new int?[] { null, 0, 3, -1 })
        {
            Assert.Equal(TreasurePlan.Move.OpenChest, TreasurePlan.Step(false, false, slot, 0));
        }
    }

    [Fact]
    public void OpenedChestWaitsTakesOrProceeds()
    {
        Assert.Equal(TreasurePlan.Move.Wait, TreasurePlan.Step(true, true, null, 0));
        Assert.Equal(TreasurePlan.Move.TakeRelic, TreasurePlan.Step(true, false, 1, 2));
        Assert.Equal(TreasurePlan.Move.Proceed, TreasurePlan.Step(true, false, 2, 2));
        Assert.Equal(TreasurePlan.Move.Proceed, TreasurePlan.Step(true, false, null, 0));
    }
}
