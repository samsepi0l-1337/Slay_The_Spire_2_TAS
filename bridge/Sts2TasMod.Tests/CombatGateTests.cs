using Sts2TasMod;
using Xunit;

public class CombatGateTests
{
    [Fact]
    public void StartOfTurnHandSelectionIsOfferedBeforeThePlayPhase()
    {
        // Round 54: TyrannyPower asks for a card to exhaust before CombatManager enters the play phase.
        Assert.Equal(CombatGate.Offer.HandSelect, CombatGate.For(playPhase: false, handSelect: true, queueBusy: true));
        Assert.Equal(CombatGate.Offer.HandSelect, CombatGate.For(playPhase: false, handSelect: true, queueBusy: false));
    }

    [Fact]
    public void HandSelectionWinsOverPlaysEvenInThePlayPhase()
    {
        // PR #28 review: while a selection is open every command is a pick, so no plays, potions or end_turn are offered.
        Assert.Equal(CombatGate.Offer.HandSelect, CombatGate.For(playPhase: true, handSelect: true, queueBusy: true));
        Assert.Equal(CombatGate.Offer.HandSelect, CombatGate.For(playPhase: true, handSelect: true, queueBusy: false));
    }

    [Fact]
    public void PlaysWaitForThePlayPhaseAndAnIdleQueue()
    {
        Assert.Equal(CombatGate.Offer.Play, CombatGate.For(playPhase: true, handSelect: false, queueBusy: false));
        Assert.Equal(CombatGate.Offer.Nothing, CombatGate.For(playPhase: true, handSelect: false, queueBusy: true));
        Assert.Equal(CombatGate.Offer.Nothing, CombatGate.For(playPhase: false, handSelect: false, queueBusy: false));
    }

    [Fact]
    public void OnePickPerHandCardAndAConfirmWhenTheHandIsEmpty()
    {
        Assert.Equal([0, 1, 2], CombatGate.HandSelectSlots(3));
        Assert.Equal([0], CombatGate.HandSelectSlots(0));
    }
}
