using Sts2TasMod;
using Xunit;

public class CombatGateTests
{
    [Fact]
    public void StartOfTurnHandSelectionIsOfferedBeforeThePlayPhase()
    {
        // Round 54: TyrannyPower asks for a card to exhaust before CombatManager enters the play phase.
        Assert.True(CombatGate.Offers(playPhase: false, handSelect: true, queueBusy: true));
        Assert.True(CombatGate.Offers(playPhase: false, handSelect: true, queueBusy: false));
    }

    [Fact]
    public void HandSelectionWhileThePlayKeepsTheQueueBusyIsOffered()
    {
        Assert.True(CombatGate.Offers(playPhase: true, handSelect: true, queueBusy: true));
    }

    [Fact]
    public void PlaysWaitForThePlayPhaseAndAnIdleQueue()
    {
        Assert.True(CombatGate.Offers(playPhase: true, handSelect: false, queueBusy: false));
        Assert.False(CombatGate.Offers(playPhase: true, handSelect: false, queueBusy: true));
        Assert.False(CombatGate.Offers(playPhase: false, handSelect: false, queueBusy: false));
    }
}
