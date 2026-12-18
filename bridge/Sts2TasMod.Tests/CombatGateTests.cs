using Sts2TasMod;
using Xunit;

public class CombatGateTests
{
    [Theory]
    [InlineData(false, false, false)]
    [InlineData(false, true, false)]
    [InlineData(true, false, true)]
    [InlineData(true, true, false)]
    public void HandSelectionOverridesPhaseAndQueue(bool playPhase, bool busy, bool canPlay)
    {
        Assert.Equal(canPlay ? CombatGate.Offer.Play : CombatGate.Offer.Nothing, CombatGate.For(playPhase, false, busy));
        Assert.Equal(CombatGate.Offer.HandSelect, CombatGate.For(playPhase, true, busy));
    }

    [Fact]
    public void OnePickPerHandCardAndAConfirmWhenTheHandIsEmpty()
    {
        Assert.Equal([0], CombatGate.HandSelectSlots(0));
        for (int count = 0; count <= 64; count++)
        {
            Dictionary<string, object?> snapshot = [];
            var actions = CombatGate.HandSelection(snapshot, count);
            Assert.Equal(Math.Max(1, count), actions.Count);
            if (count == 0)
            {
                Assert.Equal("""[{"kind":"confirm","id":"CONFIRM"}]""", System.Text.Json.JsonSerializer.Serialize(snapshot["reward_choices"]));
                Assert.Equal("choose_reward", actions[0]["action_type"]);
                var args = Assert.IsType<Dictionary<string, int>>(actions[0]["args"]);
                Assert.Equal(new KeyValuePair<string, int>("choice_slot", 0), Assert.Single(args));
                continue;
            }
            Assert.Empty(snapshot);
            for (int i = 0; i < count; i++)
            {
                Assert.Equal("play_card", actions[i]["action_type"]);
                var args = Assert.IsType<Dictionary<string, int>>(actions[i]["args"]);
                Assert.Equal(new KeyValuePair<string, int>("hand_slot", i), Assert.Single(args));
            }
        }
        Assert.Equal(int.MaxValue, CombatGate.HandSelectSlots(int.MaxValue).Count());
    }
}
