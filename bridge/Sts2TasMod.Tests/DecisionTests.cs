using Sts2TasMod;
using Xunit;

public class DecisionTests
{
    private sealed record Potion(string Id);

    [Fact]
    public void PotionUsesAreLockedPerInstanceForThreeSeconds()
    {
        var a = new Potion("FIRE_POTION");
        var b = new Potion(a.Id);
        var used = new PotionLock();
        for (long now = 0; now < 9000; now++)
        {
            if (now == 0 || now == 3001) used.Mark(a, now);
            if (now == 1000) used.Mark(b, now);
            Assert.Equal(now < 3000 || now is >= 3001 and < 6001, used.Contains(a, now));
            Assert.Equal(now is >= 1000 and < 4000, used.Contains(b, now));
        }
    }

    [Fact]
    public void RestExposesEnabledSlotsOrLeave()
    {
        foreach (bool proceed in new[] { true, false })
        for (int mask = 0; mask < 256; mask++)
        {
            var enabled = Enumerable.Range(0, 8).Select(i => (mask & (1 << i)) != 0).ToArray();
            var actions = Decisions.Rest(proceed, enabled);
            if (proceed || mask == 0)
            {
                var leave = Assert.Single(actions);
                Assert.Equal("leave_room", leave["action_type"]);
                Assert.Empty(Assert.IsType<Dictionary<string, int>>(leave["args"]));
                continue;
            }
            var slots = actions.Select(a => {
                Assert.Equal("choose_rest_option", a["action_type"]);
                return Assert.IsType<Dictionary<string, int>>(a["args"])["choice_slot"];
            });
            Assert.Equal(Enumerable.Range(0, 8).Where(i => enabled[i]), slots);
        }
    }

    [Fact]
    public void ShopRequiresStockGoldAndSpaceForPotions()
    {
        for (int mask = 0; mask < 16; mask++)
        {
            bool Flag(int bit) => (mask & bit) != 0;
            Assert.Equal(mask is 3 or 11 or 15, Decisions.CanBuy(Flag(1), Flag(2), Flag(4), Flag(8)));
        }
    }

    [Fact]
    public void RewardsRetireByInstanceAndTreasureWaitsForModels()
    {
        var screens = new[] { "0", "1", "2", "3" };
        for (int retired = 0; retired < 16; retired++)
        for (int visible = 0; visible < 16; visible++)
        {
            var set = new ProceededScreens();
            for (int i = 0; i < 4; i++)
                if ((retired & (1 << i)) != 0) set.Add((ulong)i);
            string? live = set.FirstLive(screens, s => (visible & (1 << int.Parse(s))) != 0, ulong.Parse);
            var available = Enumerable.Range(0, 4).Where(i => (visible & ~retired & (1 << i)) != 0)
                .Select(i => screens[i]).ToArray();
            Assert.Equal(available.FirstOrDefault(), live);
            foreach (bool open in new[] { false, true })
            {
                var rewards = RewardPlan.Choices(open, available);
                Assert.Equal(("proceed", "PROCEED"), rewards[^1]);
                Assert.Equal(open ? available : Array.Empty<string>(), rewards.SkipLast(1).Select(r => r.Kind));
                var holders = screens.Select(s => available.Contains(s) ? s : null);
                var plan = TreasurePlan.Choices(open, holders);
                Assert.Equal(open ? available : ["CHEST"], plan.Select(p => p.Id));
                foreach (bool pending in new[] { false, true })
                    Assert.Equal(open && available.Length == 0 && !pending, TreasurePlan.OffersLeave(plan, pending));
            }
        }
    }
}
