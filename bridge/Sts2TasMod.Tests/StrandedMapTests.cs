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
}
