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
    public void EveryCommandOpensFirstAndOnlyReadyInRangeRelicsCanBeTaken()
    {
        foreach (bool opened in new[] { false, true })
        foreach (bool pending in new[] { false, true })
        foreach (int count in Enumerable.Range(0, 9).Append(int.MaxValue))
        foreach (int? slot in new int?[] { null, int.MinValue, -1, 0, 1, count - 1, count, int.MaxValue })
        {
            var step = TreasurePlan.Step(opened, pending, slot, count);
            Assert.Equal(!opened, step == TreasurePlan.Move.OpenChest);
            Assert.Equal(opened && pending, step == TreasurePlan.Move.Wait);
            bool canTake = slot.HasValue && (uint)slot.Value < (uint)count;
            Assert.Equal(opened && !pending && canTake, step == TreasurePlan.Move.TakeRelic);
            Assert.Equal(opened && !pending && !canTake, step == TreasurePlan.Move.Proceed);
        }
    }
}
