using Sts2TasMod;
using Xunit;

public class StrandedMapTests
{
    [Fact]
    public void MapOpenedOverAnUnopenedTreasureRoomIsStranded()
    {
        // Rounds 47/58: travel finished into the treasure room, a stale proceed opened the map, travel stays off.
        Assert.True(StrandedMap.Is(mapOpen: true, traveling: false, travelEnabled: false, sinceTravelMs: 60_000, roomHasChoices: true));
    }

    [Theory]
    [InlineData(false, false, false, 60_000, true)] // map closed
    [InlineData(true, true, false, 60_000, true)]   // still travelling to the next room
    [InlineData(true, false, true, 60_000, true)]   // travel allowed: pick a node instead
    [InlineData(true, false, false, 4_999, true)]   // inside our own travel guard
    [InlineData(true, false, false, 60_000, false)] // nothing behind the map to show
    public void OtherwiseTheMapIsLeftAlone(bool mapOpen, bool traveling, bool travelEnabled, long sinceTravelMs, bool roomHasChoices)
    {
        Assert.False(StrandedMap.Is(mapOpen, traveling, travelEnabled, sinceTravelMs, roomHasChoices));
    }

    [Theory]
    [InlineData(false, 0, true)]       // our click just happened
    [InlineData(false, 4_999, true)]   // inside the 5 s guard even if travel already finished
    [InlineData(true, 9_000, true)]    // next room still entering (rounds 47/58/67: stale leave_room arrived here)
    [InlineData(true, 15_000, false)]  // IsTraveling never cleared: stop holding
    [InlineData(false, 5_000, false)]  // travel finished, guard over
    public void RoomCommandsWaitWhileTravelSettles(bool traveling, long sinceTravelMs, bool settling)
    {
        Assert.Equal(settling, StrandedMap.TravelSettling(traveling, sinceTravelMs));
    }
}
