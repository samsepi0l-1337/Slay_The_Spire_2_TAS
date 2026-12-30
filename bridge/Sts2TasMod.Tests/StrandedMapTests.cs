using Sts2TasMod;
using Xunit;

public class StrandedMapTests
{
    [Fact]
    public void OnlySettledMapsWithTravelDisabledCanBeStranded()
    {
        // Bit order: open, traveling, travel enabled, room choices.
        foreach (long ms in new[] { long.MinValue, 0, 4999, 5000, 5001, 14999, 15000, 15001, long.MaxValue })
        for (int mask = 0; mask < 16; mask++)
        {
            bool traveling = (mask & 2) != 0;
            bool settling = StrandedMap.TravelSettling(traveling, ms);
            bool stranded = StrandedMap.Is((mask & 1) != 0, traveling, (mask & 4) != 0, ms, (mask & 8) != 0);
            Assert.Equal(ms < (traveling ? 15000 : 5000), settling);
            Assert.Equal(mask == 0b1001 && ms >= 5000, stranded);
            Assert.False(settling && stranded);
        }
    }
}
